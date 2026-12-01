//! Raid planner: rank the user's own Pokémon against a raid boss and pick the best party.
//!
//! Model (a standard simplification, good for ranking):
//! - attacker DPS = fast-until-charged cycle DPS vs the boss (raid tier CPM, 15/15/15 boss),
//!   with STAB, type effectiveness, weather and shadow bonuses;
//! - boss pressure = the boss's average fast-move damage per second on that attacker, ×1.5 to
//!   account for charged moves;
//! - TDO = DPS × HP ÷ boss pressure (how much damage it deals before fainting);
//! - score = DPS³ × TDO, the usual way to balance speed against bulk.
//!
//! Pokémon whose IVs/level or moves aren't known yet get assumptions (10/10/10 IVs, the best
//! non-elite moveset); the result says so.

use crate::damage::{self, Combatant, PveContext, RaidTier};
use crate::gamedata::{normalize, GameData, Move, Species};
use crate::ivcalc::{self, Ivs};

#[derive(Clone, Debug)]
pub struct Owned {
    /// Database row id, passed back in the result.
    pub id: i64,
    pub species_id: String,
    pub cp: u32,
    pub iv: Option<Ivs>,
    pub level_idx: Option<u8>,
    pub fast: Option<String>,
    pub charged: Vec<String>,
    pub shadow: bool,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub id: i64,
    pub species: &'static Species,
    pub cp: u32,
    pub dps: f64,
    pub tdo: f64,
    /// Seconds it lasts against the boss before fainting.
    pub seconds: f64,
    pub score: f64,
    pub fast: &'static Move,
    pub charged: &'static Move,
    pub assumed_moves: bool,
    pub assumed_stats: bool,
}

fn level_for_cp(s: &Species, iv: Ivs, cp: u32) -> u8 {
    // Highest level whose CP doesn't exceed the observed CP.
    let mut best = 0;
    for idx in 0..=ivcalc::MAX_LEVEL_IDX {
        if ivcalc::cp(s.base, iv, idx) <= cp {
            best = idx;
        } else {
            break;
        }
    }
    best
}

/// Best (fast, charged) pair by cycle DPS against the boss.
fn best_moves(
    gd: &'static GameData,
    s: &'static Species,
    me: &Combatant,
    boss_def: f64,
    boss_types: [u8; 2],
    weather: &[u8],
    allow_elite: bool,
) -> Option<(&'static Move, &'static Move, f64)> {
    let ok = |i: &u16| allow_elite || !s.elite.contains(i);
    let mut best: Option<(&Move, &Move, f64)> = None;
    for f in s.fast.iter().filter(|i| ok(i)).map(|i| gd.move_at(*i)) {
        for c in s.charged.iter().filter(|i| ok(i)).map(|i| gd.move_at(*i)) {
            if let Some(d) = cycle_dps(gd, f, c, me, boss_def, boss_types, weather) {
                if best.is_none_or(|b| d > b.2) {
                    best = Some((f, c, d));
                }
            }
        }
    }
    best
}

fn hit(gd: &GameData, mv: &Move, me: &Combatant, boss_def: f64, boss_types: [u8; 2], weather: &[u8]) -> Option<u32> {
    let p = mv.pve?;
    let ctx = PveContext { weather_boosted: weather.contains(&mv.typ), ..Default::default() };
    Some(damage::pve_damage_raw(gd, mv.typ, p.power, me.attack(gd), &me.types, boss_def, boss_types, ctx))
}

fn cycle_dps(gd: &GameData, f: &Move, c: &Move, me: &Combatant, boss_def: f64, boss_types: [u8; 2], weather: &[u8]) -> Option<f64> {
    let fd = hit(gd, f, me, boss_def, boss_types, weather)?;
    let cd = hit(gd, c, me, boss_def, boss_types, weather)?;
    damage::pve_cycle_dps(f, c, fd, cd)
}

/// The Pokémon being attacked: a raid boss or a gym defender.
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub species: &'static Species,
    /// Effective attack and defense stats ((base + IV) × CPM).
    pub atk: f64,
    pub def: f64,
    /// Its HP: what "share" in results is measured against.
    pub hp: u32,
}

impl Foe {
    /// A raid boss of `tier` (15/15/15, the tier's CPM).
    pub fn raid(boss: &'static Species, tier: RaidTier) -> Self {
        Foe { species: boss, atk: (boss.base.atk + 15) as f64 * tier.cpm(), def: tier.boss_defense(boss), hp: tier.hp() }
    }

    /// A gym defender showing `cp`. Its IVs are hidden: assume 10/10/10 and the highest level
    /// that doesn't exceed the CP (a defender losing motivation shows a lower CP; this follows it).
    pub fn defender(s: &'static Species, cp: u32) -> Self {
        let iv = Ivs { atk: 10, def: 10, sta: 10 };
        let idx = level_for_cp(s, iv, cp);
        let m = ivcalc::cpm(idx);
        Foe { species: s, atk: (s.base.atk + 10) as f64 * m, def: (s.base.def + 10) as f64 * m, hp: ivcalc::hp(s.base, iv, idx) }
    }
}

/// Stand-ins for "a Pokémon of type t", one per type (built once from the game data).
static TYPE_FOES: std::sync::OnceLock<Vec<Species>> = std::sync::OnceLock::new();

/// A Team GO Rocket grunt's hint names only a type; its lineup shows up one Pokémon at a time.
/// Until then, rank against a stand-in: mono-`t`, average fully evolved stats, using every fast
/// move of that type. Rewards attackers that hit `t` hard and take its moves well.
pub fn type_foe(gd: &'static GameData, t: u8, cp: u32) -> Option<Foe> {
    let foes = TYPE_FOES.get_or_init(|| {
        let Some(template) = gd.species.first() else { return Vec::new() };
        (0..crate::types::TYPE_COUNT as u8)
            .map(|t| {
                let mut s = template.clone();
                s.id = format!("type_{}", crate::types::name(t));
                s.name = format!("{}-type", crate::types::name(t));
                s.types = [t, crate::types::NONE];
                s.base = ivcalc::BaseStats { atk: 190, def: 150, sta: 170 };
                let of_type = |fast: bool| -> Vec<u16> {
                    gd.moves.iter().enumerate().filter(|(_, m)| m.is_fast == fast && m.typ == t && m.pve.is_some()).map(|(i, _)| i as u16).collect()
                };
                s.fast = of_type(true);
                s.charged = of_type(false);
                s.elite = Vec::new();
                s
            })
            .collect()
    });
    let s = foes.get(t as usize).filter(|s| !s.fast.is_empty())?;
    Some(Foe::defender(s, cp))
}

/// Foe damage per second on `me` (average over its fast moves, ×1.5 for charged moves).
fn boss_pressure(gd: &'static GameData, foe: &Foe, me: &Combatant, weather: &[u8]) -> f64 {
    let boss = foe.species;
    let atk = foe.atk;
    let def = me.defense(gd);
    let mut sum = 0.0;
    let mut n = 0.0;
    for mv in boss.fast.iter().map(|i| gd.move_at(*i)) {
        let Some(p) = mv.pve else { continue };
        let ctx = PveContext { weather_boosted: weather.contains(&mv.typ), ..Default::default() };
        let d = damage::pve_damage_raw(gd, mv.typ, p.power, atk, &boss.types, def, me.types, ctx) as f64;
        // Bosses attack roughly every fast-move duration + ~2 s.
        sum += d / ((p.duration_ms as f64 + 2000.0) / 1000.0);
        n += 1.0;
    }
    if n == 0.0 { 1.0 } else { 1.5 * sum / n }
}

pub fn best_counters(
    gd: &'static GameData,
    boss: &'static Species,
    tier: RaidTier,
    mine: &[Owned],
    weather: &[u8],
    n: usize,
) -> Vec<Pick> {
    best_counters_vs(gd, Foe::raid(boss, tier), mine, weather, n)
}

/// Best attackers from `mine` against any foe (raid boss or gym defender), same model.
pub fn best_counters_vs(gd: &'static GameData, foe: Foe, mine: &[Owned], weather: &[u8], n: usize) -> Vec<Pick> {
    let boss = foe.species;
    let boss_def = foe.def;
    let mut picks: Vec<Pick> = Vec::new();
    for o in mine {
        let Some(s) = gd.species(&o.species_id) else { continue };
        let assumed_stats = o.iv.is_none();
        let iv = o.iv.unwrap_or(Ivs { atk: 10, def: 10, sta: 10 });
        let level_idx = o.level_idx.unwrap_or_else(|| level_for_cp(s, iv, o.cp));
        let me = Combatant { base: s.base, iv, level_idx, types: s.types, shadow: o.shadow };
        // Known moves (matched by name within this species' movepool), else the best non-elite pair.
        let by_name = |name: &str, list: &[u16]| list.iter().map(|i| gd.move_at(*i)).find(|m| normalize(&m.name) == normalize(name));
        let known_fast = o.fast.as_deref().and_then(|n| by_name(n, &s.fast));
        let known_charged: Vec<&Move> = o.charged.iter().filter_map(|n| by_name(n, &s.charged)).collect();
        let (fast, charged, dps, assumed_moves) = match (known_fast, known_charged.is_empty()) {
            (Some(f), false) => {
                let best = known_charged
                    .iter()
                    .filter_map(|c| cycle_dps(gd, f, c, &me, boss_def, boss.types, weather).map(|d| (*c, d)))
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                match best {
                    Some((c, d)) => (f, c, d, false),
                    None => continue,
                }
            }
            _ => match best_moves(gd, s, &me, boss_def, boss.types, weather, false) {
                Some((f, c, d)) => (f, c, d, true),
                None => continue,
            },
        };
        let seconds = me.hp() as f64 / boss_pressure(gd, &foe, &me, weather);
        let tdo = dps * seconds;
        picks.push(Pick { id: o.id, species: s, cp: o.cp, dps, tdo, seconds, score: dps.powi(3) * tdo, fast, charged, assumed_moves, assumed_stats });
    }
    picks.sort_by(|a, b| b.score.total_cmp(&a.score));
    picks.truncate(n);
    picks
}

/// Raid timer in seconds for a tier.
pub fn time_limit(tier: RaidTier) -> f64 {
    match tier {
        RaidTier::One | RaidTier::Three => 180.0,
        _ => 300.0,
    }
}

/// Seconds lost each time the whole party has fainted and you rejoin with the next one.
pub const REJOIN_SECONDS: f64 = 15.0;
/// Seconds lost switching in the next Pokémon after one faints.
pub const SWITCH_SECONDS: f64 = 1.0;

/// What a sequence of parties is expected to do against one boss.
#[derive(Clone, Debug, PartialEq)]
pub struct Outlook {
    pub boss_hp: u32,
    pub time_limit: f64,
    /// Per party: share of boss HP (1.0 = 100 %) one full run deals, and how long the run lasts.
    pub runs: Vec<(f64, f64)>,
    /// Party runs needed to take the boss down alone (parties used in order, then again after
    /// healing). `None` if the parties deal no damage.
    pub runs_to_win: Option<u32>,
    /// Seconds that takes, rejoins included.
    pub seconds_to_win: Option<f64>,
    /// Share of boss HP dealt alone before the timer runs out.
    pub solo_share: f64,
    /// Party runs that fit in the timer (the last may be partial).
    pub runs_in_time: f64,
    /// Trainers like you needed (each with these parties): 1 = you can solo it.
    pub trainers: u32,
    /// Revives needed: every Pokémon that faints in a run that isn't your last per party.
    pub revives: u32,
}

/// `parties`: each party's (damage before fainting, seconds alive) per Pokémon, in party order.
pub fn outlook(tier: RaidTier, parties: &[Vec<(f64, f64)>]) -> Outlook {
    let boss_hp = tier.hp();
    let limit = time_limit(tier);
    let runs: Vec<(f64, f64)> = parties
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| {
            let dmg: f64 = p.iter().map(|x| x.0).sum();
            let secs: f64 = p.iter().map(|x| x.1).sum::<f64>() + SWITCH_SECONDS * (p.len() - 1) as f64;
            (dmg / boss_hp as f64, secs)
        })
        .collect();
    let mut out = Outlook { boss_hp, time_limit: limit, runs: runs.clone(), runs_to_win: None, seconds_to_win: None, solo_share: 0.0, runs_in_time: 0.0, trainers: 0, revives: 0 };
    if runs.iter().all(|r| r.0 <= 0.0) {
        return out;
    }
    // Damage over time when cycling the parties in order, until the boss falls or 10 cycles.
    let (mut t, mut share, mut n) = (0.0f64, 0.0f64, 0u32);
    let mut in_time_done = false;
    for i in 0..runs.len() * 50 {
        let (s, secs) = runs[i % runs.len()];
        let start = if i == 0 { 0.0 } else { t + REJOIN_SECONDS };
        // Timer: the part of this run that fits.
        if !in_time_done {
            if start + secs <= limit {
                out.solo_share = share + s;
                out.runs_in_time = (i + 1) as f64;
            } else {
                let frac = ((limit - start) / secs).clamp(0.0, 1.0);
                out.solo_share = share + s * frac;
                out.runs_in_time = i as f64 + frac;
                in_time_done = true;
            }
        }
        // Ending early when the boss falls mid-run.
        if share + s >= 1.0 {
            let frac = (1.0 - share) / s;
            out.runs_to_win = Some(n + 1);
            out.seconds_to_win = Some(start + secs * frac);
            break;
        }
        share += s;
        t = start + secs;
        n += 1;
    }
    if !in_time_done && out.runs_to_win.is_some() {
        out.solo_share = out.solo_share.max(1.0);
    }
    out.trainers = if out.solo_share >= 1.0 { 1 } else { (1.0 / out.solo_share.max(1e-6)).ceil() as u32 };
    // Revives: after each party's first run, re-using it means reviving its Pokémon.
    if let Some(n) = out.runs_to_win {
        let sizes: Vec<u32> = parties.iter().filter(|p| !p.is_empty()).map(|p| p.len() as u32).collect();
        out.revives = (sizes.len() as u32..n).map(|i| sizes[i as usize % sizes.len()]).sum();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::embedded;

    fn owned(id: i64, sp: &str, cp: u32) -> Owned {
        Owned { id, species_id: sp.into(), cp, iv: None, level_idx: None, fast: None, charged: vec![], shadow: false }
    }

    #[test]
    fn fighting_types_top_vs_snorlax() {
        let g = embedded().unwrap();
        let boss = g.species("snorlax").unwrap();
        let mine = vec![
            owned(1, "machamp", 2469),
            owned(2, "pidgey", 300),
            owned(3, "lucario", 2500),
            owned(4, "gengar", 2200),
            owned(5, "caterpie", 81),
        ];
        let p = best_counters(g, boss, RaidTier::Three, &mine, &[], 3);
        assert_eq!(p.len(), 3);
        let ids: Vec<i64> = p.iter().map(|x| x.id).collect();
        assert!(ids.contains(&1) && ids.contains(&3), "{ids:?}");
        assert!(p[0].dps > 5.0 && p[0].tdo > 0.0);
        assert!(p.iter().all(|x| x.assumed_moves && x.assumed_stats));
    }

    #[test]
    fn known_moves_are_used() {
        let g = embedded().unwrap();
        let boss = g.species("snorlax").unwrap();
        let mut m = owned(1, "machamp", 2469);
        m.iv = Some(Ivs { atk: 15, def: 13, sta: 14 });
        m.fast = Some("Karate Chop".into());
        m.charged = vec!["Close Combat".into()];
        let p = best_counters(g, boss, RaidTier::Three, &[m], &[], 6);
        assert_eq!(p[0].fast.name, "Karate Chop");
        assert_eq!(p[0].charged.name, "Close Combat");
        assert!(!p[0].assumed_moves && !p[0].assumed_stats);
    }

    #[test]
    fn outlook_counts_runs_and_trainers() {
        // Tier 5 (15000 HP, 300 s). One party: 6 × 1000 damage, 6 × 20 s.
        let party = vec![(1000.0, 20.0); 6];
        let o = outlook(RaidTier::Five, &[party.clone()]);
        assert!((o.runs[0].0 - 0.4).abs() < 1e-9);
        assert_eq!(o.runs_to_win, Some(3));
        // Run = 125 s, rejoin 15 s: runs end at 125, 265; the third would end at 405 > 300.
        assert!(o.runs_in_time > 2.0 && o.runs_in_time < 3.0);
        assert!(o.solo_share > 0.8 && o.solo_share < 1.0, "{o:?}");
        assert_eq!(o.trainers, 2);
        assert_eq!(o.revives, 12);
        // Two different parties: no revives until the third run.
        let o2 = outlook(RaidTier::Five, &[party.clone(), party]);
        assert_eq!(o2.revives, 6);
        // An easy tier 1: done in the first run.
        let o3 = outlook(RaidTier::One, &[vec![(1000.0, 20.0)]]);
        assert_eq!(o3.runs_to_win, Some(1));
        assert_eq!(o3.trainers, 1);
        assert!(o3.seconds_to_win.unwrap() < 20.0);
    }
}
