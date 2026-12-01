//! Reads a raid boss from the raid screen (before joining) or the raid lobby: the boss species
//! and its tier.
//!
//! The tier icons are pictures, not text, but a raid boss's CP is fixed by its species and tier:
//! `CP = ⌊(atk + 15) · √(def + 15) · √(boss HP) / 10⌋` (Mewtwo, tier 5: 54148). So the CP on
//! screen both proves this is a raid boss (a gym defender's CP never matches) and gives the
//! tier. Without a readable CP, raid words on screen ("RAID", "PRIVATE GROUP", …) are needed and
//! the tier is guessed from the species (legendary → 5, mega → mega, else 3).

use crate::damage::RaidTier;
use crate::detail::Line;
use crate::gamedata::{normalize, tag, GameData, Species};
use crate::gym::clean_name;

#[derive(Clone, Debug)]
pub struct RaidBoss {
    pub species: &'static Species,
    pub cp: Option<u32>,
    pub tier: RaidTier,
    /// The tier was worked out from the CP (otherwise guessed from the species).
    pub tier_from_cp: bool,
}

const TIERS: [RaidTier; 5] = [RaidTier::One, RaidTier::Three, RaidTier::Five, RaidTier::Mega, RaidTier::MegaLegendary];

/// Raid tier as the app passes it around: 1, 3, 5, 6 = mega, 7 = legendary mega.
pub fn tier_number(t: RaidTier) -> i32 {
    match t {
        RaidTier::One => 1,
        RaidTier::Three => 3,
        RaidTier::Five => 5,
        RaidTier::Mega => 6,
        RaidTier::MegaLegendary => 7,
    }
}

/// The CP a raid boss of `s` shows at `tier`.
pub fn boss_cp(s: &Species, tier: RaidTier) -> u32 {
    let a = (s.base.atk + 15) as f64;
    let d = ((s.base.def + 15) as f64).sqrt();
    (a * d * (tier.hp() as f64).sqrt() / 10.0).floor() as u32
}

/// Usual tier of a species when the CP can't tell.
pub fn default_tier(s: &Species) -> RaidTier {
    let legendary = s.has(tag::LEGENDARY) || s.has(tag::MYTHICAL) || s.has(tag::ULTRA_BEAST);
    match (s.has(tag::MEGA), legendary) {
        (true, true) => RaidTier::MegaLegendary,
        (true, false) => RaidTier::Mega,
        (false, true) => RaidTier::Five,
        _ => RaidTier::Three,
    }
}

/// Numbers that may be the boss CP: "CP 54148", "54148", "54,148".
fn cp_numbers(lines: &[Line]) -> Vec<u32> {
    lines
        .iter()
        .filter_map(|l| {
            let up = l.text.trim().to_uppercase();
            let rest = up.strip_prefix("CP").unwrap_or(&up).trim();
            let digits: String = rest.chars().filter(|c| !matches!(c, ',' | '.' | ' ')).collect();
            (digits.len() >= 3 && digits.len() <= 6 && digits.chars().all(|c| c.is_ascii_digit())).then(|| digits.parse().ok()).flatten()
        })
        .collect()
}

/// The species a line names: "Mewtwo", "Mega Gengar", "MEGA CHARIZARD Y", "Gengar CP 9000".
fn species_named(gd: &'static GameData, text: &str) -> Vec<&'static Species> {
    let up = text.to_uppercase();
    let text = up.find(" CP").map_or(text, |i| &text[..i]);
    let Some(name) = clean_name(text) else { return vec![] };
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = words.first().map(|w| w.to_uppercase()).unwrap_or_default();
    if first == "MEGA" || first == "PRIMAL" {
        // "Mega Charizard X": the X/Y form is in the species id.
        let last = words.last().map(|w| w.to_lowercase()).filter(|w| words.len() > 2 && (w == "x" || w == "y"));
        let base = if last.is_some() { words[1..words.len() - 1].join(" ") } else { words[1..].join(" ") };
        let mut megas: Vec<&Species> = gd.species_by_name(&base).into_iter().filter(|s| s.has(tag::MEGA) || s.id.contains("primal")).collect();
        if let Some(xy) = last {
            megas.retain(|s| s.id.ends_with(&format!("_{xy}")));
        }
        return megas;
    }
    let all = gd.species_by_name(&name);
    // The plain form first (regional forms can't be told apart by name).
    let mut plain: Vec<&Species> = all.iter().filter(|s| !s.has(tag::SHADOW) && !s.has(tag::MEGA)).copied().collect();
    plain.extend(all.iter().filter(|s| !s.has(tag::SHADOW) && s.has(tag::MEGA)).copied());
    plain
}

/// Phrases only raid screens show. Plain "raid" isn't enough: the detail page's "GYMS & RAIDS",
/// medals ("AT A RAID") and Remote Raid Passes in the shop all say it.
fn has_raid_words(lines: &[Line]) -> bool {
    lines.iter().any(|l| {
        let n = normalize(&l.text);
        n == "raid" || n.contains("privategroup") || n.contains("invitefriends") || n.contains("raidbattle")
    })
}

pub fn read(gd: &'static GameData, lines: &[Line]) -> Option<RaidBoss> {
    let cps = cp_numbers(lines);
    let mut named: Vec<(&Line, &'static Species)> = Vec::new();
    for l in lines {
        for s in species_named(gd, &l.text) {
            named.push((l, s));
        }
    }
    // A species and a CP that fit a raid tier exactly (±1 for rounding).
    for (_, s) in &named {
        for &cp in &cps {
            for t in TIERS {
                if boss_cp(s, t).abs_diff(cp) <= 1 {
                    return Some(RaidBoss { species: s, cp: Some(cp), tier: t, tier_from_cp: true });
                }
            }
        }
    }
    if !has_raid_words(lines) {
        return None;
    }
    // The boss name is the topmost species name (my party's nicknames are further down).
    let (_, s) = named.iter().filter(|(l, _)| l.cy() < 0.6).min_by(|a, b| a.0.t.total_cmp(&b.0.t))?;
    Some(RaidBoss { species: s, cp: None, tier: default_tier(s), tier_from_cp: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::embedded;

    #[test]
    fn boss_cp_formula() {
        let g = embedded().unwrap();
        assert_eq!(boss_cp(g.species("mewtwo").unwrap(), RaidTier::Five), 54148);
    }
}
