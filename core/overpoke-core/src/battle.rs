//! Reads a trainer / Team GO Rocket battle screen: my active Pokémon (name + CP, top left), the
//! opponent (CP + species, top right) and my benched Pokémon's CPs (right edge, or the "Switch
//! in a new Pokémon?" dialog). Used by the live matchup overlay.

use crate::detail::Line;
use crate::gamedata::{GameData, Species};

#[derive(Clone, Debug, PartialEq)]
pub struct BattleScreen {
    /// My active Pokémon's nickname as shown, and its CP.
    pub my_name: Option<String>,
    pub my_cp: Option<u32>,
    /// CPs of my other Pokémon visible on screen (bench column or switch dialog).
    pub bench: Vec<u32>,
    pub their_cp: u32,
    pub their_name: String,
}

/// "CP 2553", "CP2467", "cP 1500" → 2553. Rejects anything else on the line.
fn cp_of(s: &str) -> Option<u32> {
    let t = s.trim().trim_matches(|c: char| !c.is_alphanumeric());
    let up = t.to_uppercase();
    let rest = up.strip_prefix("CP")?.trim();
    if rest.is_empty() || rest.len() > 5 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok().filter(|&n| (10..=10000).contains(&n))
}

/// "PP015DFB587 CP 2553" → ("PP015DFB587", 2553).
fn name_and_cp(s: &str) -> Option<(String, u32)> {
    let up = s.to_uppercase();
    let i = up.rfind("CP")?;
    let cp = cp_of(&s[i..])?;
    let name = s[..i].trim().to_string();
    Some((name, cp))
}

/// The battle screen, or `None` when the top bar (both sides' CPs) isn't readable.
pub fn read(lines: &[Line]) -> Option<BattleScreen> {
    let top: Vec<&Line> = lines.iter().filter(|l| l.cy() < 0.12 && l.cy() > 0.03).collect();
    // Opponent: a "CP n" on the right half, with its species name to the right of it (or on the
    // same line after the CP).
    let their_cp_line = top.iter().find(|l| l.l > 0.45 && (cp_of(&l.text).is_some() || l.text.to_uppercase().starts_with("CP")))?;
    let (their_cp, their_name) = match cp_of(&their_cp_line.text) {
        Some(cp) => {
            let name = top.iter().filter(|l| l.l > their_cp_line.r - 0.01 && (l.cy() - their_cp_line.cy()).abs() < 0.02).min_by(|a, b| a.l.total_cmp(&b.l))?;
            (cp, name.text.trim().to_string())
        }
        None => {
            // "CP 2909 Phantump" on one line.
            let up = their_cp_line.text.trim();
            let mut parts = up.splitn(3, ' ');
            let (_, n, name) = (parts.next()?, parts.next()?, parts.next()?);
            (n.parse().ok()?, name.trim().to_string())
        }
    };
    if their_name.is_empty() || their_name.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // Me: "NAME CP n" on the left, or the name and "CP n" as two lines.
    let left: Vec<&&Line> = top.iter().filter(|l| l.r < 0.5).collect();
    let (mut my_name, mut my_cp) = (None, None);
    for l in &left {
        if let Some(cp) = cp_of(&l.text) {
            my_cp = Some(cp);
        } else if let Some((n, cp)) = name_and_cp(&l.text) {
            my_cp = Some(cp);
            if !n.is_empty() {
                my_name = Some(n);
            }
        } else if my_name.is_none() && !l.text.trim().is_empty() {
            my_name = Some(l.text.trim().to_string());
        }
    }
    // Bench: CPs further down on the right edge, or in the switch dialog.
    let mut bench: Vec<u32> = lines
        .iter()
        .filter(|l| l.cy() > 0.4 && l.cy() < 0.9)
        .filter_map(|l| cp_of(&l.text))
        .filter(|cp| Some(*cp) != my_cp)
        .collect();
    bench.dedup();
    bench.truncate(2);
    Some(BattleScreen { my_name, my_cp, bench, their_cp, their_name })
}

/// The opponent's species from its displayed name. In a Team GO Rocket battle the opponent is
/// a shadow Pokémon. Regional forms can't be told apart by name: the plain form comes first.
pub fn opponent_species<'a>(gd: &'a GameData, name: &str, rocket: bool) -> Option<&'a Species> {
    let all = gd.species_by_name(name);
    let plain = all.iter().find(|s| !s.has(crate::gamedata::tag::SHADOW) && !s.has(crate::gamedata::tag::MEGA)).copied().or_else(|| all.first().copied())?;
    if rocket {
        if let Some(s) = gd.species(&format!("{}_shadow", plain.id)) {
            return Some(s);
        }
    }
    Some(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::parse_lines;
    use crate::gamedata::embedded;

    const FIGHT: &str = "0.0354 0.0696 0.3955 0.0828\tPP015DFB587 CP 2553
0.6013 0.0697 0.7203 0.0829\tCP 2909
0.8164 0.0701 0.9586 0.0836\tPhantump
0.5498 0.4097 0.8553 0.4247\tSUPER EFFECTIVE!
0.8244 0.5619 0.9620 0.6001\t\"сP 2д67
0.8432 0.6632 0.9568 0.6830\tCP 2334
0.4212 0.9404 0.5723 0.9535\tOVERHEAT
";
    const SWITCH: &str = "0.0386 0.0698 0.2412 0.0828\tPP015DFB587
0.2733 0.0697 0.3955 0.0829\tCP 2553
0.6012 0.0696 0.7204 0.0831\tCP 6615
0.8166 0.0695 0.9583 0.0831\tTrevenant
0.2347 0.7471 0.7621 0.7674\tSwitch in a new Pokémon?
0.2416 0.7884 0.4075 0.8147\tCP2467
0.5939 0.7913 0.7564 0.8113\tCP2334
0.2026 0.9128 0.4437 0.9288\tPPOFNFFEZG2
";

    #[test]
    fn reads_the_top_bar_and_bench() {
        let b = read(&parse_lines(FIGHT)).unwrap();
        assert_eq!(b.my_name.as_deref(), Some("PP015DFB587"));
        assert_eq!(b.my_cp, Some(2553));
        assert_eq!(b.their_cp, 2909);
        assert_eq!(b.their_name, "Phantump");
        assert_eq!(b.bench, vec![2334]); // the garbled "сP 2д67" is skipped, not misread
        let s = read(&parse_lines(SWITCH)).unwrap();
        assert_eq!(s.my_cp, Some(2553));
        assert_eq!(s.their_name, "Trevenant");
        assert_eq!(s.bench, vec![2467, 2334]);
    }

    #[test]
    fn not_a_battle() {
        assert!(read(&parse_lines("0.2990 0.5174 0.6977 0.5351\tCHOOSE YOUR PARTY\n0.2026 0.6612 0.3923 0.6846\tCP 1408\n")).is_none());
    }

    #[test]
    fn rocket_opponents_are_shadows() {
        let g = embedded().unwrap();
        assert_eq!(opponent_species(g, "Trevenant", true).unwrap().id, "trevenant_shadow");
        assert_eq!(opponent_species(g, "Azumarill", false).unwrap().id, "azumarill");
    }
}
