//! Reads the screens of a battle against a rival team's gym (not raids, not trainer battles):
//!
//! - lobby: "OPPONENTS", the defenders' CPs, "GO BATTLE!", "Recommended Battle Party";
//! - versus: "DHELMISE", "CP 329", "0 BATTLES WON" (top left; my side is bottom right);
//! - next up: "NEXT UP:" then "DECIDUEYE CP 236" between defenders;
//! - battle: my name and CP top left, the timer bubble top centre, the defender's name with its
//!   CP *under* it top right (Rocket and trainer battles put the CP left of the name instead);
//! - won: "GREAT WORK!" "You defeated this Gym".
//!
//! Only text is used: the thumbnail classifier takes these frames for encounters, catch screens
//! or Rocket battles (same arena background).

use crate::detail::Line;
use crate::gamedata::normalize;

#[derive(Clone, Debug, PartialEq)]
pub enum GymScreen {
    /// The gym's defenders, by CP in screen order (their species aren't written on this screen).
    Lobby { defenders: Vec<u32> },
    /// The defender about to be fought (VS screen or "NEXT UP").
    Defender { name: String, cp: u32 },
    /// A gym battle frame.
    Battle { my_name: Option<String>, my_cp: Option<u32>, timer: Option<u32>, name: String, cp: u32 },
    /// "You defeated this Gym".
    Won,
}

/// "CP 2553", "CP2467", "cP 1500", "p236" (the C lost) → the number. Nothing else on the line.
pub(crate) fn cp_of(s: &str) -> Option<u32> {
    let t = s.trim().trim_matches(|c: char| !c.is_alphanumeric());
    let up = t.to_uppercase();
    let rest = up.strip_prefix("CP").or_else(|| up.strip_prefix('P'))?.trim();
    if rest.is_empty() || rest.len() > 5 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok().filter(|&n| (10..=10000).contains(&n))
}

/// "DHELMISE • •", "• Decidueye" → "DHELMISE", "Decidueye". `None` unless there are 3+ letters.
pub(crate) fn clean_name(s: &str) -> Option<String> {
    let t = s.trim_matches(|c: char| !c.is_alphabetic() && c != '♀' && c != '♂').trim();
    (t.chars().filter(|c| c.is_alphabetic()).count() >= 3).then(|| t.to_string())
}

/// "DECIDUEYE CP 236" → ("DECIDUEYE", 236).
fn name_and_cp(s: &str) -> Option<(String, u32)> {
    let up = s.to_uppercase();
    let i = up.rfind("CP")?;
    let cp = cp_of(&s[i..])?;
    Some((clean_name(&s[..i])?, cp))
}

fn find<'a>(lines: &'a [Line], key: &str) -> Option<&'a Line> {
    lines.iter().find(|l| normalize(&l.text).contains(key))
}

/// Whether two boxes overlap horizontally.
fn overlaps(a: &Line, b: &Line) -> bool {
    a.l < b.r && b.l < a.r
}

pub fn read(lines: &[Line]) -> Option<GymScreen> {
    if find(lines, "defeatedthisgym").is_some() {
        return Some(GymScreen::Won);
    }
    if let Some(next) = lines.iter().find(|l| normalize(&l.text).starts_with("nextup")) {
        // Usually two lines; the name and CP can also follow on the same line.
        let same = next.text.split_once(':').and_then(|(_, rest)| name_and_cp(rest));
        let below = || {
            lines
                .iter()
                .filter(|l| l.t >= next.b - 0.005 && l.t < next.b + 0.15)
                .min_by(|a, b| a.t.total_cmp(&b.t))
                .and_then(|l| name_and_cp(&l.text))
        };
        if let Some((name, cp)) = same.or_else(below) {
            return Some(GymScreen::Defender { name, cp });
        }
    }
    let go = lines.iter().find(|l| normalize(&l.text) == "gobattle");
    let opponents = lines.iter().find(|l| normalize(&l.text) == "opponents");
    if go.is_some() || opponents.is_some() {
        let top = opponents.map_or(0.1, |l| l.b);
        let bottom = go.map_or(0.45, |l| l.t);
        let mut cps: Vec<&Line> = lines.iter().filter(|l| l.t > top && l.b < bottom + 0.005).filter(|l| cp_of(&l.text).is_some()).collect();
        // Row by row, left to right.
        cps.sort_by(|a, b| ((a.cy() * 20.0) as i32, a.l).partial_cmp(&((b.cy() * 20.0) as i32, b.l)).unwrap());
        return Some(GymScreen::Lobby { defenders: cps.iter().filter_map(|l| cp_of(&l.text)).take(6).collect() });
    }
    // VS: "0 BATTLES WON" under the defender's CP, under its name (top half; mine is at the bottom).
    if let Some(won) = lines.iter().find(|l| l.cy() < 0.4 && normalize(&l.text).ends_with("battleswon")) {
        let cp_line = lines
            .iter()
            .filter(|l| overlaps(l, won) && l.b <= won.t + 0.01 && l.b > won.t - 0.06 && cp_of(&l.text).is_some())
            .max_by(|a, b| a.b.total_cmp(&b.b));
        if let Some(cp_line) = cp_line {
            let name = lines
                .iter()
                .filter(|l| overlaps(l, cp_line) && l.b <= cp_line.t + 0.01 && l.b > cp_line.t - 0.06 && cp_of(&l.text).is_none())
                .max_by(|a, b| a.b.total_cmp(&b.b))
                .and_then(|l| clean_name(&l.text));
            if let (Some(name), Some(cp)) = (name, cp_of(&cp_line.text)) {
                return Some(GymScreen::Defender { name, cp });
            }
        }
    }
    read_battle(lines)
}

fn read_battle(lines: &[Line]) -> Option<GymScreen> {
    let top: Vec<&Line> = lines.iter().filter(|l| l.cy() < 0.13 && l.cy() > 0.03).collect();
    // The defender: a "CP n" on the right with its name just above it.
    let (name, cp) = top.iter().filter(|l| l.l > 0.6).find_map(|cp_line| {
        let cp = cp_of(&cp_line.text)?;
        let name = top
            .iter()
            .filter(|l| l.l > 0.5 && overlaps(l, cp_line) && l.cy() < cp_line.cy() - 0.008 && l.b < cp_line.t + 0.015)
            .find_map(|l| clean_name(&l.text))?;
        Some((name, cp))
    })?;
    if normalize(&name).chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // Me: "CP n" on the left with my Pokémon's name above it (or "NAME CP n" on one line).
    let mut my_cp = None;
    let mut my_name = None;
    if let Some(l) = top.iter().find(|l| l.r < 0.45 && cp_of(&l.text).is_some()) {
        my_cp = cp_of(&l.text);
        my_name = top
            .iter()
            .filter(|n| n.r < 0.5 && n.cy() < l.cy() - 0.008 && overlaps(n, l))
            .find_map(|n| n.text.split_whitespace().next().map(String::from));
    } else if let Some((n, c)) = top.iter().filter(|l| l.r < 0.5).find_map(|l| name_and_cp(&l.text)) {
        my_cp = Some(c);
        my_name = Some(n);
    }
    // The timer bubble: a bare number (seconds left) at the top centre.
    let timer = top
        .iter()
        .filter(|l| l.cx() > 0.4 && l.cx() < 0.6)
        .find_map(|l| l.text.trim().parse::<u32>().ok().filter(|&n| n <= 300));
    Some(GymScreen::Battle { my_name, my_cp, timer, name, cp })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::parse_lines;

    #[test]
    fn cps_and_names() {
        assert_eq!(cp_of("CP 329"), Some(329));
        assert_eq!(cp_of("CP1686"), Some(1686));
        assert_eq!(cp_of("p236"), Some(236));
        assert_eq!(cp_of("CP L"), None);
        assert_eq!(clean_name("DHELMISE • •").as_deref(), Some("DHELMISE"));
        assert_eq!(clean_name("• Decidueye").as_deref(), Some("Decidueye"));
        assert_eq!(clean_name("•0"), None);
    }

    #[test]
    fn rocket_top_bar_is_not_a_gym_battle() {
        // Rocket/trainer battles: the CP is left of the opponent's name, on the same row.
        let rocket = "0.0354 0.0696 0.3955 0.0828\tPP015DFB587 CP 2553
0.6013 0.0697 0.7203 0.0829\tCP 2909
0.8164 0.0701 0.9586 0.0836\tPhantump
";
        assert_eq!(read(&parse_lines(rocket)), None);
    }
}
