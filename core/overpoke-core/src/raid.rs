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

/// Boss damage per second on `me` (average over its fast moves, ×1.5 for charged moves).
fn boss_pressure(gd: &'static GameData, boss: &'static Species, tier: RaidTier, me: &Combatant, weather: &[u8]) -> f64 {
    let atk = (boss.base.atk + 15) as f64 * tier.cpm();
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
    let boss_def = tier.boss_defense(boss);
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
        let tdo = dps * me.hp() as f64 / boss_pressure(gd, boss, tier, &me, weather);
        picks.push(Pick { id: o.id, species: s, cp: o.cp, dps, tdo, score: dps.powi(3) * tdo, fast, charged, assumed_moves, assumed_stats });
    }
    picks.sort_by(|a, b| b.score.total_cmp(&a.score));
    picks.truncate(n);
    picks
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
}
