//! Damage maths for raids/gyms (PvE) and trainer battles (PvP).
//!
//! Both modes use the same core formula:
//! `damage = floor(0.5 × power × (attack / defense) × multipliers) + 1`
//! where attack/defense are effective stats `(base + IV) × CPM` (× shadow bonus).

use crate::gamedata::{GameData, Move, Species};
use crate::ivcalc::{self, BaseStats, Ivs};
use crate::types;

/// One battling Pokémon.
#[derive(Clone, Copy, Debug)]
pub struct Combatant {
    pub base: BaseStats,
    pub iv: Ivs,
    pub level_idx: u8,
    pub types: [u8; 2],
    pub shadow: bool,
}

impl Combatant {
    pub fn from_species(s: &Species, iv: Ivs, level_idx: u8) -> Self {
        Self {
            base: s.base,
            iv,
            level_idx,
            types: s.types,
            shadow: s.has(crate::gamedata::tag::SHADOW),
        }
    }

    pub fn attack(&self, gd: &GameData) -> f64 {
        let a = (self.base.atk + self.iv.atk as u16) as f64 * ivcalc::cpm(self.level_idx);
        if self.shadow { a * gd.mult.shadow_atk as f64 } else { a }
    }

    pub fn defense(&self, gd: &GameData) -> f64 {
        let d = (self.base.def + self.iv.def as u16) as f64 * ivcalc::cpm(self.level_idx);
        if self.shadow { d * gd.mult.shadow_def as f64 } else { d }
    }

    pub fn cp_now(&self) -> u32 {
        ivcalc::cp(self.base, self.iv, self.level_idx)
    }

    pub fn hp(&self) -> u32 {
        ivcalc::hp(self.base, self.iv, self.level_idx)
    }

    fn has_type(&self, t: u8) -> bool {
        self.types.contains(&t)
    }
}

/// Stat-stage multiplier used by PvP buffs/debuffs, stages clamped to −4..=4:
/// +1 → 1.25, +2 → 1.5 … +4 → 2.0; −1 → 0.8, −2 → 0.667 … −4 → 0.5.
pub fn stage_multiplier(stage: i8) -> f64 {
    let s = stage.clamp(-4, 4) as f64;
    if s >= 0.0 { (4.0 + s) / 4.0 } else { 4.0 / (4.0 - s) }
}

fn formula(power: f64, atk: f64, def: f64, mult: f64) -> u32 {
    (0.5 * power * (atk / def) * mult).floor() as u32 + 1
}

// ---------------------------------------------------------------- PvP

/// Stat stages active on each side during a PvP battle.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stages {
    pub attacker_atk: i8,
    pub defender_def: i8,
}

/// PvP damage of `mv` from `atk` onto `def`. `charge` is the charge-up score (1.0 = Excellent;
/// the game now always awards full charge in GO Battle League).
pub fn pvp_damage(gd: &GameData, mv: &Move, atk: &Combatant, def: &Combatant, stages: Stages, charge: f64) -> u32 {
    let stab = if atk.has_type(mv.typ) { gd.mult.stab as f64 } else { 1.0 };
    let eff = types::effectiveness(&gd.chart, mv.typ, def.types) as f64;
    let mult = stab * eff * gd.mult.pvp_bonus as f64 * charge;
    let a = atk.attack(gd) * stage_multiplier(stages.attacker_atk);
    let d = def.defense(gd) * stage_multiplier(stages.defender_def);
    formula(mv.pvp_power as f64, a, d, mult)
}

/// How many fast moves are needed to reach a charged move's energy cost.
pub fn fast_moves_to_charge(fast: &Move, charged: &Move) -> u32 {
    if fast.pvp_energy == 0 {
        return u32::MAX;
    }
    (charged.pvp_energy as u32).div_ceil(fast.pvp_energy as u32)
}

/// Turns needed to charge (`fast_moves_to_charge × fast turns`).
pub fn turns_to_charge(fast: &Move, charged: &Move) -> u32 {
    fast_moves_to_charge(fast, charged).saturating_mul(fast.pvp_turns.max(1) as u32)
}

// ---------------------------------------------------------------- PvE

/// Raid / gym context.
#[derive(Clone, Copy, Debug, Default)]
pub struct PveContext {
    /// Move type is boosted by the current weather.
    pub weather_boosted: bool,
    /// Friendship level with a raid partner, 0 = none … 4 = best.
    pub friendship: u8,
    /// Any other multiplier (mega boost 1.1 / 1.3, party power 2.0, …). 1.0 = none.
    pub extra: f64,
}

pub fn pve_damage(gd: &GameData, mv: &Move, atk: &Combatant, def: &Combatant, ctx: PveContext) -> Option<u32> {
    let pve = mv.pve?;
    Some(pve_damage_raw(gd, mv.typ, pve.power, atk.attack(gd), &atk.types, def.defense(gd), def.types, ctx))
}

#[allow(clippy::too_many_arguments)]
pub fn pve_damage_raw(
    gd: &GameData,
    move_type: u8,
    power: u16,
    attack: f64,
    attacker_types: &[u8; 2],
    defense: f64,
    defender_types: [u8; 2],
    ctx: PveContext,
) -> u32 {
    let stab = if attacker_types.contains(&move_type) { gd.mult.stab as f64 } else { 1.0 };
    let weather = if ctx.weather_boosted { gd.mult.weather as f64 } else { 1.0 };
    let friend = gd.mult.friendship[ctx.friendship.min(4) as usize] as f64;
    let extra = if ctx.extra > 0.0 { ctx.extra } else { 1.0 };
    let eff = types::effectiveness(&gd.chart, move_type, defender_types) as f64;
    formula(power as f64, attack, defense, stab * weather * friend * eff * extra)
}

/// Raid boss tiers: (CPM, HP). Bosses always have 15/15/15 IVs.
/// Values are the long-standing community-measured constants; VERIFY when Niantic changes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaidTier {
    One,
    Three,
    Five,
    Mega,
    MegaLegendary,
}

impl RaidTier {
    pub fn cpm(self) -> f64 {
        match self {
            RaidTier::One => 0.5974,
            RaidTier::Three => 0.73,
            RaidTier::Five | RaidTier::Mega | RaidTier::MegaLegendary => 0.79,
        }
    }

    pub fn hp(self) -> u32 {
        match self {
            RaidTier::One => 600,
            RaidTier::Three => 3600,
            RaidTier::Five => 15000,
            RaidTier::Mega => 9000,
            RaidTier::MegaLegendary => 22500,
        }
    }

    /// Defense stat of a raid boss of `species` (used as the PvE defender).
    pub fn boss_defense(self, s: &Species) -> f64 {
        (s.base.def + 15) as f64 * self.cpm()
    }
}

/// Simple PvE cycle DPS: fast moves until the charged move is affordable, then the charged move.
/// Ignores dodging, energy from damage taken and battle-start delays.
pub fn pve_cycle_dps(fast: &Move, charged: &Move, fast_dmg: u32, charged_dmg: u32) -> Option<f64> {
    let (f, c) = (fast.pve?, charged.pve?);
    if f.energy_delta <= 0 || c.energy_delta >= 0 || f.duration_ms == 0 {
        return None;
    }
    let n = ((-c.energy_delta) as f64 / f.energy_delta as f64).ceil();
    let dmg = n * fast_dmg as f64 + charged_dmg as f64;
    let time = (n * f.duration_ms as f64 + c.duration_ms as f64) / 1000.0;
    Some(dmg / time)
}

/// Breakpoints: the attacker levels (within `levels`) at which the damage of `mv` increases
/// against a fixed defender. Returns `(level_idx, damage)` pairs, the first entry being the
/// starting level.
pub fn breakpoints(
    gd: &GameData,
    mv: &Move,
    attacker: &Combatant,
    defender: &Combatant,
    levels: std::ops::RangeInclusive<u8>,
    pvp: bool,
) -> Vec<(u8, u32)> {
    let mut out: Vec<(u8, u32)> = Vec::new();
    for idx in levels {
        let a = Combatant { level_idx: idx, ..*attacker };
        let d = if pvp {
            pvp_damage(gd, mv, &a, defender, Stages::default(), 1.0)
        } else {
            match pve_damage(gd, mv, &a, defender, PveContext::default()) {
                Some(d) => d,
                None => return out,
            }
        };
        if out.last().is_none_or(|(_, last)| d > *last) {
            out.push((idx, d));
        }
    }
    out
}
