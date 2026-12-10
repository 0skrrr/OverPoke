//! IV estimate on the encounter screen (before catching), from the species and CP alone.
//!
//! The encounter pill shows `Name / CP ###`. How narrow the estimate gets depends on where the
//! Pokémon comes from, because each source has fixed level ranges and IV floors:
//!
//! | Source                         | Level            | Weather boosted | IV floor (boosted) |
//! |--------------------------------|------------------|-----------------|--------------------|
//! | Wild                           | 1–30             | 6–35            | 0 (4)              |
//! | Shadow from Team GO Rocket     | 8                | 13              | 0 (4)              |
//! | Raid / Max Battle catch        | 20               | 25              | 10 (10)            |
//! | Research encounter             | 15               | —               | 10                 |
//!
//! Shiny, costume and gender don't change stats. Sources/levels are the community-measured rules;
//! revisit if the game changes them.

use crate::detail::Line;
use crate::gamedata::{tag, GameData, Species};
use crate::ivcalc::{self, idx_of, Candidate, ScanInput};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Wild,
    Shadow,
    Raid,
    Research,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Wild => "wild",
            Source::Shadow => "shadow",
            Source::Raid => "raid",
            Source::Research => "research",
        }
    }

    /// (level range as half-level indices, IV floor)
    fn rules(self, boosted: bool) -> ((u8, u8), u8) {
        let lv = |a: f32, b: f32| (idx_of(a), idx_of(b));
        match (self, boosted) {
            (Source::Wild, false) => (lv(1.0, 30.0), 0),
            (Source::Wild, true) => (lv(6.0, 35.0), 4),
            (Source::Shadow, false) => (lv(8.0, 8.0), 0),
            (Source::Shadow, true) => (lv(13.0, 13.0), 4),
            (Source::Raid, false) => (lv(20.0, 20.0), 10),
            (Source::Raid, true) => (lv(25.0, 25.0), 10),
            (Source::Research, _) => (lv(15.0, 15.0), 10),
        }
    }
}

/// Name and CP from the encounter pill ("Baltoy  CP535") or "A wild Baltoy appeared!".
pub fn read_pill(lines: &[Line]) -> Option<(String, u32)> {
    for cp_line in lines.iter().filter(|l| l.t < 0.35) {
        let compact: String = cp_line.text.to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
        let Some(i) = compact.find("CP") else { continue };
        let digits: String = compact[i + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(cp) = digits.parse::<u32>() else { continue };
        if !(10..=10000).contains(&cp) {
            continue;
        }
        // Name: same row, left of the CP (or before "CP" on the same line).
        let before = cp_line.text[..cp_line.text.to_uppercase().find("CP").unwrap_or(0)].trim();
        let name = if before.len() > 1 {
            Some(before.to_string())
        } else {
            lines
                .iter()
                .filter(|l| l.r <= cp_line.l + 0.02 && (l.cy() - cp_line.cy()).abs() < 0.02)
                .max_by(|a, b| a.r.total_cmp(&b.r))
                .map(|l| l.text.trim().to_string())
        };
        if let Some(n) = name {
            let n = n.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            if !n.is_empty() {
                return Some((n, cp));
            }
        }
    }
    None
}

#[derive(Clone, Debug)]
pub struct Estimate {
    pub species: &'static Species,
    pub cp: u32,
    pub source: Source,
    pub boosted: bool,
    pub candidates: Vec<Candidate>,
}

/// `boosted`: Some(true/false) if the weather is known, None to consider both.
pub fn estimate(gd: &'static GameData, name: &str, cp: u32, source: Source, boosted: Option<bool>) -> Option<Estimate> {
    let species: Vec<&Species> = gd
        .species_by_name(name)
        .into_iter()
        .filter(|s| !s.has(tag::SHADOW) && !s.has(tag::MEGA) && !s.has(tag::SUPER_MEGA))
        .collect();
    let options: Vec<bool> = match boosted {
        Some(b) => vec![b],
        None => vec![false, true],
    };
    let mut best: Option<Estimate> = None;
    for s in species {
        for &b in &options {
            let (levels, floor) = source.rules(b);
            let c = ivcalc::solve(s.base, &ScanInput { cp, level_range: Some(levels), iv_floor: floor, ..Default::default() });
            if c.is_empty() {
                continue;
            }
            match &mut best {
                // Same species, other weather: merge (weather unknown).
                Some(e) if std::ptr::eq(e.species, s) => e.candidates.extend(c),
                Some(_) => {}
                None => best = Some(Estimate { species: s, cp, source, boosted: b, candidates: c }),
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::embedded;

    fn l(t: f32, l_: f32, r: f32, text: &str) -> Line {
        Line { l: l_, t, r, b: t + 0.02, text: text.into() }
    }

    #[test]
    fn reads_pill() {
        let lines = vec![l(0.12, 0.2, 0.33, "Baltoy"), l(0.12, 0.4, 0.55, "CP 535")];
        assert_eq!(read_pill(&lines), Some(("Baltoy".into(), 535)));
        assert_eq!(read_pill(&[l(0.12, 0.2, 0.6, "Doduo / CP527")]), Some(("Doduo".into(), 527)));
    }

    #[test]
    fn shadow_is_much_narrower_than_wild() {
        let g = embedded().unwrap();
        let wild = estimate(g, "Cubone", 199, Source::Wild, Some(false)).unwrap();
        // Cubone L8 CP range ~ 150–210; a real Rocket catch.
        let shadow = estimate(g, "Cubone", 199, Source::Shadow, Some(false)).unwrap();
        assert!(shadow.candidates.len() < wild.candidates.len());
        assert!(shadow.candidates.iter().all(|c| c.level_idx == idx_of(8.0)));
    }

    #[test]
    fn raid_floor_applies() {
        let g = embedded().unwrap();
        let s = g.species("machamp").unwrap();
        let cp = ivcalc::cp(s.base, ivcalc::Ivs { atk: 15, def: 15, sta: 15 }, idx_of(20.0));
        let e = estimate(g, "Machamp", cp, Source::Raid, Some(false)).unwrap();
        assert!(e.candidates.iter().all(|c| c.iv.atk >= 10 && c.iv.def >= 10 && c.iv.sta >= 10));
        assert!(e.candidates.iter().any(|c| c.iv == ivcalc::Ivs { atk: 15, def: 15, sta: 15 }));
    }
}
