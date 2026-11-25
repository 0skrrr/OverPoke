//! CP / HP / IV maths for Pokémon GO.
//!
//! Levels are stored as "half-level index": `idx = (level - 1) * 2`, so level 1 → 0,
//! level 1.5 → 1, … level 51 → 100. That keeps everything in integers.

/// Base stats of a species/form (from the game master).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseStats {
    pub atk: u16,
    pub def: u16,
    pub sta: u16,
}

/// Individual values, each 0..=15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ivs {
    pub atk: u8,
    pub def: u8,
    pub sta: u8,
}

impl Ivs {
    pub fn percent(&self) -> f32 {
        (self.atk as f32 + self.def as f32 + self.sta as f32) / 45.0 * 100.0
    }
}

/// CP multiplier for whole levels 1..=55, from the game master (`PLAYER_LEVEL_SETTINGS`,
/// float32 values). Half levels are derived (see [`cpm`]).
const CPM_WHOLE: [f64; 55] = [
    0.094, 0.16639787, 0.21573247, 0.25572005, 0.29024988, 0.3210876, 0.34921268, 0.3752356,
    0.39956728, 0.4225, 0.44310755, 0.4627984, 0.48168495, 0.49985844, 0.51739395, 0.5343543,
    0.5507927, 0.5667545, 0.5822789, 0.5974, 0.6121573, 0.6265671, 0.64065295, 0.65443563,
    0.667934, 0.6811649, 0.69414365, 0.7068842, 0.7193991, 0.7317, 0.7377695, 0.74378943,
    0.74976104, 0.7556855, 0.76156384, 0.76739717, 0.7731865, 0.77893275, 0.784637, 0.7903,
    0.7953, 0.8003, 0.8053, 0.8103, 0.8153, 0.8203, 0.8253, 0.8303, 0.8353, 0.8403, 0.8453,
    0.8503, 0.8553, 0.8603, 0.8653,
];

/// Highest half-level index (level 55, the top of the game master's CPM table).
pub const MAX_LEVEL_IDX: u8 = 108;

/// Convert a half-level index to the human level (e.g. 57 → 29.5).
pub fn level_of(idx: u8) -> f32 {
    1.0 + idx as f32 / 2.0
}

/// Convert a human level (1.0, 1.5, …) to a half-level index.
pub fn idx_of(level: f32) -> u8 {
    ((level - 1.0) * 2.0).round() as u8
}

/// CP multiplier for a half-level index. Half levels use the game's
/// `sqrt((a² + b²) / 2)` interpolation.
pub fn cpm(idx: u8) -> f64 {
    let whole = (idx / 2) as usize;
    if idx % 2 == 0 || whole + 1 >= CPM_WHOLE.len() {
        CPM_WHOLE[whole]
    } else {
        let a = CPM_WHOLE[whole];
        let b = CPM_WHOLE[whole + 1];
        ((a * a + b * b) / 2.0).sqrt()
    }
}

pub fn cp(base: BaseStats, iv: Ivs, idx: u8) -> u32 {
    let m = cpm(idx);
    let a = (base.atk + iv.atk as u16) as f64;
    let d = (base.def + iv.def as u16) as f64;
    let s = (base.sta + iv.sta as u16) as f64;
    let v = (a * d.sqrt() * s.sqrt() * m * m / 10.0).floor() as u32;
    v.max(10)
}

pub fn hp(base: BaseStats, iv: Ivs, idx: u8) -> u32 {
    let v = ((base.sta + iv.sta as u16) as f64 * cpm(idx)).floor() as u32;
    v.max(10)
}

/// Constraints read from the screen. Every field narrows the search.
#[derive(Clone, Debug, Default)]
pub struct ScanInput {
    /// 0 = not readable (a big Pokémon drawn over the CP): then HP, stardust and the appraisal
    /// bars have to do.
    pub cp: u32,
    pub hp: Option<u32>,
    /// Inclusive half-level index range, e.g. from the stardust cost or a fixed-level
    /// source (raid = 20 / 25 boosted, hatch = 20, research = 15).
    pub level_range: Option<(u8, u8)>,
    /// Minimum IV per stat (trade / lucky = 12, raid / hatch / research = 10, weather 4…).
    pub iv_floor: u8,
    /// Appraisal bars as inclusive ranges per stat, if read.
    pub atk_range: Option<(u8, u8)>,
    pub def_range: Option<(u8, u8)>,
    pub sta_range: Option<(u8, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub level_idx: u8,
    pub iv: Ivs,
}

/// Brute-force every (level, IV) combination that reproduces the observed CP/HP.
/// At most 101 × 4096 ≈ 414k cheap evaluations; with an HP filter most are rejected early.
pub fn solve(base: BaseStats, input: &ScanInput) -> Vec<Candidate> {
    let (lo, hi) = input.level_range.unwrap_or((0, MAX_LEVEL_IDX));
    let rng = |r: Option<(u8, u8)>| {
        let (a, b) = r.unwrap_or((0, 15));
        (a.max(input.iv_floor), b.min(15))
    };
    let (a_lo, a_hi) = rng(input.atk_range);
    let (d_lo, d_hi) = rng(input.def_range);
    let (s_lo, s_hi) = rng(input.sta_range);

    let mut out = Vec::new();
    for idx in lo..=hi.min(MAX_LEVEL_IDX) {
        for s in s_lo..=s_hi {
            let probe = Ivs { atk: 0, def: 0, sta: s };
            if let Some(h) = input.hp {
                if hp(base, probe, idx) != h {
                    continue;
                }
            }
            for a in a_lo..=a_hi {
                for d in d_lo..=d_hi {
                    let iv = Ivs { atk: a, def: d, sta: s };
                    if input.cp == 0 || cp(base, iv, idx) == input.cp {
                        out.push(Candidate { level_idx: idx, iv });
                    }
                }
            }
        }
    }
    out
}

/// PvP league definition.
#[derive(Clone, Copy, Debug)]
pub struct League {
    pub cp_cap: u32,
    /// Highest half-level index allowed (level 50 = 98, level 51 with best buddy = 100).
    pub max_level_idx: u8,
}

pub const GREAT: League = League { cp_cap: 1500, max_level_idx: 98 };
pub const ULTRA: League = League { cp_cap: 2500, max_level_idx: 98 };
pub const MASTER: League = League { cp_cap: u32::MAX, max_level_idx: 98 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PvpResult {
    /// 1 = best.
    pub rank: u16,
    pub level_idx: u8,
    pub cp: u32,
    pub stat_product: f64,
    /// Percentage of the rank-1 stat product.
    pub percent: f64,
}

fn best_level(base: BaseStats, iv: Ivs, league: League) -> Option<u8> {
    // CP is monotonic in level → binary search the highest level under the cap.
    if cp(base, iv, 0) > league.cp_cap {
        return None;
    }
    let (mut lo, mut hi) = (0u8, league.max_level_idx);
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if cp(base, iv, mid) <= league.cp_cap {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Some(lo)
}

fn stat_product(base: BaseStats, iv: Ivs, idx: u8) -> f64 {
    let m = cpm(idx);
    let a = (base.atk + iv.atk as u16) as f64 * m;
    let d = (base.def + iv.def as u16) as f64 * m;
    let s = hp(base, iv, idx) as f64;
    a * d * s
}

/// Stat product + best level for every IV spread (respecting `iv_floor`) in a league.
fn spreads(base: BaseStats, league: League, iv_floor: u8) -> Vec<(f64, Ivs, u8)> {
    let mut all = Vec::with_capacity(4096);
    for a in iv_floor..=15 {
        for d in iv_floor..=15 {
            for s in iv_floor..=15 {
                let iv = Ivs { atk: a, def: d, sta: s };
                if let Some(idx) = best_level(base, iv, league) {
                    all.push((stat_product(base, iv, idx), iv, idx));
                }
            }
        }
    }
    all
}

fn result(base: BaseStats, all: &[(f64, Ivs, u8)], sp: f64, iv: Ivs, idx: u8) -> PvpResult {
    let best = all.iter().map(|x| x.0).fold(f64::MIN, f64::max);
    PvpResult {
        rank: 1 + all.iter().filter(|x| x.0 > sp).count() as u16,
        level_idx: idx,
        cp: cp(base, iv, idx),
        stat_product: sp,
        percent: sp / best * 100.0,
    }
}

/// Rank `target` among all 4096 IV spreads (respecting `iv_floor`) for a league.
pub fn pvp_rank(base: BaseStats, target: Ivs, league: League, iv_floor: u8) -> Option<PvpResult> {
    let all = spreads(base, league, iv_floor);
    let (sp, _, idx) = *all.iter().find(|x| x.1 == target)?;
    Some(result(base, &all, sp, target, idx))
}

/// The rank-1 spread for a league.
pub fn pvp_best(base: BaseStats, league: League, iv_floor: u8) -> Option<(Ivs, PvpResult)> {
    let all = spreads(base, league, iv_floor);
    let (sp, iv, idx) = *all.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((iv, result(base, &all, sp, iv, idx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MACHAMP: BaseStats = BaseStats { atk: 234, def: 159, sta: 207 };
    const MEDICHAM: BaseStats = BaseStats { atk: 121, def: 152, sta: 155 };

    #[test]
    fn cpm_half_level_interpolation() {
        assert!((cpm(idx_of(40.5)) - 0.792_803_95).abs() < 1e-6);
        assert_eq!(cpm(idx_of(40.0)), 0.7903);
    }

    /// Real screenshot: lucky Machamp, CP 2469, 157 HP, nicknamed ⑮⑬⑭.
    #[test]
    fn solves_real_machamp() {
        let input = ScanInput { cp: 2469, hp: Some(157), iv_floor: 12, ..Default::default() };
        let c = solve(MACHAMP, &input);
        assert!(c.contains(&Candidate { level_idx: idx_of(28.5), iv: Ivs { atk: 15, def: 13, sta: 14 } }), "{c:?}");
    }

    #[test]
    fn floor_and_minimum_cp() {
        let iv = Ivs { atk: 0, def: 0, sta: 0 };
        assert_eq!(cp(BaseStats { atk: 1, def: 1, sta: 1 }, iv, 0), 10);
    }

    #[test]
    fn medicham_hundo_is_near_top_but_under_cap() {
        // Medicham hundo is 1618 CP at L50, so it must be levelled down under 1500,
        // yet it stays a strong spread.
        let r = pvp_rank(MEDICHAM, Ivs { atk: 15, def: 15, sta: 15 }, GREAT, 0).unwrap();
        assert!(r.cp <= 1500 && r.level_idx < 98, "{r:?}");
        assert!(r.percent > 95.0, "{r:?}"); // known: ~96.2%, lvl 43.5, 1495 CP
        assert!(r.percent <= 100.0);
    }

    #[test]
    fn machamp_great_league_low_attack_beats_hundo() {
        let hundo = pvp_rank(MACHAMP, Ivs { atk: 15, def: 15, sta: 15 }, GREAT, 0).unwrap();
        let low = pvp_rank(MACHAMP, Ivs { atk: 0, def: 15, sta: 15 }, GREAT, 0).unwrap();
        assert!(low.rank < hundo.rank);
        assert!(hundo.cp <= 1500 && low.cp <= 1500);
    }
}
