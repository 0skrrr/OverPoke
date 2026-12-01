//! PvP matchups for planning: how each of my party's Pokémon fares 1-v-1 against an opponent.
//!
//! A small turn-based simulation (1 turn = 0.5 s), the same idea as the usual battle simulators
//! but simpler:
//! - each side repeats its fast move and fires its charged move as soon as it has the energy;
//! - fast-move damage lands when the move finishes, charged moves land at once (the side with the
//!   higher attack goes first when both fire on the same turn);
//! - each side may shield the first `shields` charged moves it takes (a shield leaves 1 damage);
//! - stat buffs/debuffs, switching and baiting are ignored.
//!
//! Battle rating (0–1000, like the simulators): 500 × share of the opponent's HP taken +
//! 500 × share of my own HP left. Above 500 is a win.

use crate::damage::{self, Combatant, Stages};
use crate::gamedata::{normalize, GameData, Move, Species};
use crate::ivcalc::{self, Ivs, League};

/// One side of a matchup.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub species: &'static Species,
    pub c: Combatant,
    pub fast: &'static Move,
    pub charged: &'static Move,
    /// The moves were guessed (not read from this Pokémon's page).
    pub assumed_moves: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    /// 0..=1000; above 500 means my Pokémon wins.
    pub rating: u16,
    /// Share (0..=1) of my HP left when the battle ends.
    pub my_hp_left: f64,
    /// Share (0..=1) of the opponent's HP left.
    pub their_hp_left: f64,
    /// Seconds until the battle ends.
    pub seconds: f64,
}

/// Damage per turn of a fast + charged pair onto `def`, counting the charged move by how much
/// energy the fast move earns. Used to pick sensible moves.
fn dpt(gd: &GameData, f: &Move, c: &Move, me: &Combatant, def: &Combatant) -> f64 {
    if f.pvp_turns == 0 || c.pvp_energy == 0 {
        return 0.0;
    }
    let fd = damage::pvp_damage(gd, f, me, def, Stages::default(), 1.0) as f64;
    let cd = damage::pvp_damage(gd, c, me, def, Stages::default(), 1.0) as f64;
    let turns = f.pvp_turns as f64;
    fd / turns + (f.pvp_energy as f64 / turns) * (cd / c.pvp_energy as f64)
}

/// A typical opponent of no particular type, to choose "generally best" moves.
fn neutral_target(me: &Combatant) -> Combatant {
    Combatant { types: [crate::types::NONE, crate::types::NONE], shadow: false, ..*me }
}

/// Best non-elite moveset in general (not tuned to one opponent, so it stays honest).
pub fn default_moves(gd: &'static GameData, s: &'static Species, me: &Combatant) -> Option<(&'static Move, &'static Move)> {
    let target = neutral_target(me);
    let ok = |i: &&u16| !s.elite.contains(i);
    let mut best: Option<(&Move, &Move, f64)> = None;
    for f in s.fast.iter().filter(ok).map(|i| gd.move_at(*i)) {
        for c in s.charged.iter().filter(ok).map(|i| gd.move_at(*i)) {
            let d = dpt(gd, f, c, me, &target);
            if best.is_none_or(|b| d > b.2) {
                best = Some((f, c, d));
            }
        }
    }
    best.map(|(f, c, _)| (f, c))
}

/// Highest level index whose CP doesn't exceed `cp`.
pub fn level_for_cp(s: &Species, iv: Ivs, cp: u32) -> u8 {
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

/// One of my Pokémon as it is now (its CP), with its known moves where available.
pub fn mine(
    gd: &'static GameData,
    s: &'static Species,
    cp: u32,
    iv: Option<Ivs>,
    shadow: bool,
    fast: Option<&str>,
    charged: &[String],
) -> Option<Fighter> {
    let iv = iv.unwrap_or(Ivs { atk: 10, def: 10, sta: 10 });
    let c = Combatant { base: s.base, iv, level_idx: level_for_cp(s, iv, cp), types: s.types, shadow: shadow || s.has(crate::gamedata::tag::SHADOW) };
    let by_name = |name: &str, list: &[u16]| list.iter().map(|i| gd.move_at(*i)).find(|m| normalize(&m.name) == normalize(name));
    let known_fast = fast.and_then(|n| by_name(n, &s.fast));
    let known_charged: Vec<&'static Move> = charged.iter().filter_map(|n| by_name(n, &s.charged)).collect();
    let (df, dc) = default_moves(gd, s, &c)?;
    let target = neutral_target(&c);
    let f = known_fast.unwrap_or(df);
    let ch = known_charged
        .iter()
        .copied()
        .max_by(|a, b| dpt(gd, f, a, &c, &target).total_cmp(&dpt(gd, f, b, &c, &target)))
        .unwrap_or(dc);
    Some(Fighter { species: s, c, fast: f, charged: ch, assumed_moves: known_fast.is_none() || known_charged.is_empty() })
}

/// A typical opponent in a league: 15/15/15 at the highest level under the cap (level 50 max).
pub fn opponent(gd: &'static GameData, s: &'static Species, league: League) -> Option<Fighter> {
    let iv = Ivs { atk: 15, def: 15, sta: 15 };
    let mut idx = 0;
    for i in 0..=league.max_level_idx.min(ivcalc::MAX_LEVEL_IDX) {
        if ivcalc::cp(s.base, iv, i) <= league.cp_cap {
            idx = i;
        }
    }
    if ivcalc::cp(s.base, iv, 0) > league.cp_cap {
        return None;
    }
    let c = Combatant::from_species(s, iv, idx);
    let (f, ch) = default_moves(gd, s, &c)?;
    Some(Fighter { species: s, c, fast: f, charged: ch, assumed_moves: true })
}

/// An opponent seen in battle: 15/15/15 at the highest level whose CP doesn't exceed the CP
/// shown (Team GO Rocket Pokémon show boosted CPs; those are capped at the top level).
pub fn opponent_at_cp(gd: &'static GameData, s: &'static Species, cp: u32) -> Option<Fighter> {
    let iv = Ivs { atk: 15, def: 15, sta: 15 };
    let idx = level_for_cp(s, iv, cp);
    let c = Combatant::from_species(s, iv, idx);
    let (f, ch) = default_moves(gd, s, &c)?;
    Some(Fighter { species: s, c, fast: f, charged: ch, assumed_moves: true })
}

/**
 * The opponent at this CP with every moveset it can legally have (elite moves left out): its
 * moves are hidden until it uses them, so a live verdict has to hold across all of them.
 */
pub fn opponent_movesets(gd: &'static GameData, s: &'static Species, cp: u32) -> Vec<Fighter> {
    let iv = Ivs { atk: 15, def: 15, sta: 15 };
    let c = Combatant::from_species(s, iv, level_for_cp(s, iv, cp));
    let ok = |i: &&u16| !s.elite.contains(i);
    let mut out = Vec::new();
    for f in s.fast.iter().filter(ok).map(|i| gd.move_at(*i)) {
        for ch in s.charged.iter().filter(ok).map(|i| gd.move_at(*i)) {
            out.push(Fighter { species: s, c, fast: f, charged: ch, assumed_moves: true });
        }
    }
    out
}

/// My Pokémon against every moveset the opponent may have: (its worst case, its best case).
pub fn simulate_range(gd: &GameData, me: &Fighter, them: &[Fighter], shields: u8) -> Option<(Outcome, Outcome)> {
    let all: Vec<Outcome> = them.iter().map(|t| simulate(gd, me, t, shields)).collect();
    let worst = *all.iter().min_by_key(|o| o.rating)?;
    let best = *all.iter().max_by_key(|o| o.rating)?;
    Some((worst, best))
}

struct State {
    hp: f64,
    max: f64,
    energy: u32,
    /// Turns left on the fast move in progress (0 = free to act).
    busy: u8,
    shields: u8,
}

/// Simulate one 1-v-1 with `shields` shields on each side.
pub fn simulate(gd: &GameData, me: &Fighter, them: &Fighter, shields: u8) -> Outcome {
    let mut a = State { hp: me.c.hp() as f64, max: me.c.hp() as f64, energy: 0, busy: 0, shields };
    let mut b = State { hp: them.c.hp() as f64, max: them.c.hp() as f64, energy: 0, busy: 0, shields };
    let hit = |f: &Fighter, t: &Fighter, mv: &Move| damage::pvp_damage(gd, mv, &f.c, &t.c, Stages::default(), 1.0) as f64;
    let (a_fast, a_charged) = (hit(me, them, me.fast), hit(me, them, me.charged));
    let (b_fast, b_charged) = (hit(them, me, them.fast), hit(them, me, them.charged));
    let a_first = me.c.attack(gd) >= them.c.attack(gd);
    let mut turn = 0u32;
    // 4 minutes is the battle timer; nobody lasts that long 1-v-1, but stay safe.
    while a.hp > 0.0 && b.hp > 0.0 && turn < 480 {
        turn += 1;
        // Charged moves fire when free and affordable.
        let a_throw = a.busy == 0 && me.charged.pvp_energy > 0 && a.energy >= me.charged.pvp_energy as u32;
        let b_throw = b.busy == 0 && them.charged.pvp_energy > 0 && b.energy >= them.charged.pvp_energy as u32;
        let order: [bool; 2] = if a_first { [true, false] } else { [false, true] };
        for side_a in order {
            let (throws, atk, def, dmg, cost) = if side_a {
                (a_throw, &mut a, &mut b, a_charged, me.charged.pvp_energy as u32)
            } else {
                (b_throw, &mut b, &mut a, b_charged, them.charged.pvp_energy as u32)
            };
            if !throws || atk.hp <= 0.0 {
                continue;
            }
            atk.energy -= cost;
            if def.shields > 0 {
                def.shields -= 1;
                def.hp -= 1.0;
            } else {
                def.hp -= dmg;
            }
        }
        if a.hp <= 0.0 || b.hp <= 0.0 {
            break;
        }
        // Fast moves: start when free, land when finished.
        if a.busy == 0 && !a_throw {
            a.busy = me.fast.pvp_turns.max(1);
        }
        if b.busy == 0 && !b_throw {
            b.busy = them.fast.pvp_turns.max(1);
        }
        let mut land_a = false;
        let mut land_b = false;
        if a.busy > 0 {
            a.busy -= 1;
            land_a = a.busy == 0;
        }
        if b.busy > 0 {
            b.busy -= 1;
            land_b = b.busy == 0;
        }
        if land_a {
            b.hp -= a_fast;
            a.energy = (a.energy + me.fast.pvp_energy as u32).min(100);
        }
        if land_b {
            a.hp -= b_fast;
            b.energy = (b.energy + them.fast.pvp_energy as u32).min(100);
        }
    }
    let my_left = (a.hp.max(0.0) / a.max).clamp(0.0, 1.0);
    let their_left = (b.hp.max(0.0) / b.max).clamp(0.0, 1.0);
    let rating = (500.0 * (1.0 - their_left) + 500.0 * my_left).round() as u16;
    Outcome { rating, my_hp_left: my_left, their_hp_left: their_left, seconds: turn as f64 * 0.5 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::embedded;
    use crate::ivcalc::GREAT;

    fn sp(id: &str) -> &'static Species {
        embedded().unwrap().species(id).unwrap()
    }

    #[test]
    fn type_advantage_wins() {
        let g = embedded().unwrap();
        // A fighting type beats a normal type of similar strength and loses to a psychic type.
        let me = mine(g, sp("machamp"), 1500, Some(Ivs { atk: 5, def: 15, sta: 15 }), false, None, &[]).unwrap();
        let snorlax = opponent(g, sp("snorlax"), GREAT).unwrap();
        let alakazam = opponent(g, sp("alakazam"), GREAT).unwrap();
        let w = simulate(g, &me, &snorlax, 1);
        let l = simulate(g, &me, &alakazam, 1);
        assert!(w.rating > 500, "{w:?}");
        assert!(l.rating < 500, "{l:?}");
        assert!(w.my_hp_left > 0.0 && w.their_hp_left == 0.0);
        assert!(l.my_hp_left == 0.0);
    }

    #[test]
    fn mirror_is_close_and_shields_slow_it_down() {
        let g = embedded().unwrap();
        let m = mine(g, sp("azumarill"), 1500, Some(Ivs { atk: 15, def: 15, sta: 15 }), false, None, &[]).unwrap();
        let o = opponent(g, sp("azumarill"), GREAT).unwrap();
        let r0 = simulate(g, &m, &o, 0);
        let r2 = simulate(g, &m, &o, 2);
        assert!((300..=700).contains(&r0.rating), "{r0:?}");
        assert!(r2.seconds >= r0.seconds);
    }

    #[test]
    fn live_range_covers_every_moveset() {
        let g = embedded().unwrap();
        // Mightyena (Sucker Punch / Play Rough) vs a CP 1497 Minior, from a real battle it lost:
        // it beats a Rollout Minior, but a Take Down one takes it down with it.
        let me = mine(g, sp("mightyena"), 1257, Some(Ivs { atk: 15, def: 13, sta: 15 }), false, Some("Sucker Punch"), &["Play Rough".to_string()]).unwrap();
        let minior = crate::battle::opponent_species(g, "Minior", false).unwrap();
        let them = opponent_movesets(g, minior, 1497);
        assert!(them.len() > 1);
        let (worst, best) = simulate_range(g, &me, &them, 2).unwrap();
        assert!(worst.rating <= best.rating);
        assert!(worst.rating <= 500 && best.rating > 500, "worst {worst:?} best {best:?}");
    }

    #[test]
    fn known_moves_are_kept() {
        let g = embedded().unwrap();
        let m = mine(g, sp("machamp"), 1500, None, false, Some("Karate Chop"), &["Close Combat".to_string()]).unwrap();
        assert_eq!(m.fast.name, "Karate Chop");
        assert_eq!(m.charged.name, "Close Combat");
        assert!(!m.assumed_moves);
    }
}
