//! Reads a Pokémon detail page from OCR output and works out species, level and IVs.
//!
//! Input: OCR lines as `left top right bottom<TAB>text`, coordinates normalised to 0..1 with the
//! origin top-left (the Android app produces this from ML Kit; `tools/ocr.swift` produces the
//! same from Apple Vision for test fixtures).
//!
//! The layout facts this relies on (screen-catalogue.md, real screenshots):
//! - `CP####` top-centre (may be merged with candy fly-ins: "CP19 2SEWADDOLE CAND")
//! - name/nickname directly above `xx / yy HP`; optional "LUCKY POKÉMON" between them
//! - tag chips between the HP line and the weight row
//! - weight (`3.07kg`) left, types (`BUG / GRASS`) centre, height (`0.41m`) right
//! - candy name (`MACHOP CANDY`, sometimes split over two lines) in the middle column
//! - `POWER UP` followed on the same row by the stardust cost and candy cost
//! - moves listed below `GYMS & RAIDS`

use crate::gamedata::{normalize, tag, GameData, Species};
use crate::ivcalc::{self, Candidate, ScanInput};
use crate::types;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
    pub text: String,
}

impl Line {
    pub fn cy(&self) -> f32 {
        (self.t + self.b) / 2.0
    }
    pub fn cx(&self) -> f32 {
        (self.l + self.r) / 2.0
    }
    fn upper(&self) -> String {
        self.text.to_uppercase()
    }
}

/// OCR sometimes returns Cyrillic or Greek letters that look exactly like Latin ones
/// ("CР661" with a Cyrillic Р, "х8" with a Cyrillic х). Map those homoglyphs to Latin so every
/// reader can match plain text. Accented Latin letters (Czech place names) are left alone.
pub fn latinize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'З' | 'з' => '3',
            'А' | 'Α' => 'A',
            'В' | 'Β' => 'B',
            'С' | 'Ϲ' => 'C',
            'Е' | 'Ε' => 'E',
            'Н' | 'Η' => 'H',
            'І' | 'Ι' => 'I',
            'Ј' => 'J',
            'К' | 'Κ' => 'K',
            'М' | 'Μ' => 'M',
            'Ν' => 'N',
            'О' | 'Ο' => 'O',
            'Р' | 'Ρ' => 'P',
            'Ѕ' => 'S',
            'Т' | 'Τ' => 'T',
            'Х' | 'Χ' => 'X',
            'У' | 'Υ' => 'Y',
            'Ζ' => 'Z',
            'а' => 'a',
            'с' => 'c',
            'е' => 'e',
            'і' => 'i',
            'ј' => 'j',
            'о' | 'ο' => 'o',
            'р' | 'ρ' => 'p',
            'ѕ' => 's',
            'х' | 'χ' => 'x',
            'у' => 'y',
            other => other,
        })
        .collect()
}

pub fn parse_lines(s: &str) -> Vec<Line> {
    s.lines()
        .filter_map(|line| {
            let (coords, text) = line.split_once('\t')?;
            let v: Vec<f32> = coords.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (v.len() == 4).then(|| Line { l: v[0], t: v[1], r: v[2], b: v[3], text: latinize(text.trim()) })
        })
        .collect()
}

/// Everything read from the page, before game-data resolution.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetailPage {
    pub cp: Option<u32>,
    pub hp: Option<u32>,
    pub hp_max: Option<u32>,
    pub name: Option<String>,
    pub lucky: bool,
    pub tags: Vec<String>,
    /// The tag band (between HP and weight) was on screen, so `tags` is the full set: an empty
    /// list really means "no tags". False on scrolled or half-drawn pages.
    pub tags_read: bool,
    pub weight: Option<String>,
    pub height: Option<String>,
    pub types: Vec<u8>,
    pub candy: Option<String>,
    pub stardust_cost: Option<u32>,
    pub moves: Vec<String>,
    /// A PURIFY button is only shown on shadow Pokémon.
    pub shadow: bool,
    /// "CAUGHT AFTER DEFEATING LEADER CLIFF" style caption, with place and date below it.
    pub caught_how: Option<String>,
    pub caught_place: Option<String>,
    pub caught_date: Option<String>,
}

fn digits(s: &str) -> Option<u32> {
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    d.parse().ok()
}

fn parse_cp(lines: &[Line]) -> Option<u32> {
    for l in lines.iter().filter(|l| l.t < 0.2) {
        let compact: String = l.upper().chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(i) = compact.find("CP") {
            let num: String = compact[i + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = num.parse::<u32>() {
                if (10..=10000).contains(&v) {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn parse_hp(lines: &[Line]) -> Option<(usize, u32, u32)> {
    lines.iter().enumerate().find_map(|(i, l)| {
        let u = l.upper();
        let body = u.strip_suffix("HP")?.trim();
        let (a, b) = body.split_once('/')?;
        Some((i, digits(a)?, digits(b)?))
    })
}

fn parse_unit(text: &str, unit: &str) -> Option<String> {
    let t = text.trim().to_lowercase();
    let n = t.strip_suffix(unit)?.trim();
    (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| n.to_string())
}

/// Parse the raw page. Pure layout logic, no game data needed.
pub fn read_page(lines: &[Line]) -> DetailPage {
    let mut p = DetailPage { cp: parse_cp(lines), ..Default::default() };
    let hp = parse_hp(lines);
    let hp_line = hp.map(|(i, _, _)| &lines[i]);
    if let Some((_, h, m)) = hp {
        p.hp = Some(h);
        p.hp_max = Some(m);
    }
    p.lucky = lines.iter().any(|l| l.upper().contains("LUCKY POK"));

    if let Some(hl) = hp_line {
        // Name: the closest centred line above the HP line that isn't the lucky banner.
        p.name = lines
            .iter()
            .filter(|l| l.b <= hl.t + 0.005 && l.t > hl.t - 0.1 && (l.cx() - 0.5).abs() < 0.15)
            .filter(|l| !l.upper().contains("LUCKY POK"))
            .max_by(|a, b| a.b.total_cmp(&b.b))
            .map(|l| l.text.trim_end_matches(['.', '•', ' ']).to_string());
    }

    // Weight / height row.
    let weight = lines.iter().find_map(|l| parse_unit(&l.text, "kg").map(|v| (v, l)));
    p.height = lines.iter().find_map(|l| parse_unit(&l.text, "m"));
    if let Some((w, wl)) = &weight {
        p.weight = Some(w.clone());
        // Types: centre column on the label row just below the weight value.
        for l in lines.iter().filter(|l| l.t > wl.t && l.t < wl.b + 0.04 && (l.cx() - 0.5).abs() < 0.15) {
            let ts: Vec<u8> = l.text.split('/').filter_map(types::by_name).collect();
            if !ts.is_empty() {
                p.types = ts;
            }
        }
        // Tags: centred chips between the HP line and the weight row.
        if let Some(hl) = hp_line {
            // The professor and the appraisal panel cover the tag chips: then the band says
            // nothing about tags (an empty reading must not remove them).
            let appraising = lines.iter().any(|l| {
                let t = l.upper();
                t.contains("WAS CAUGHT ON") || t.contains("AVAILABLE TO ANALYZE") || matches!(t.trim(), "ATTACK" | "DEFENSE")
            });
            p.tags_read = !appraising;
            p.tags = lines
                .iter()
                .filter(|l| l.t > hl.b && l.b < wl.t && l.cx() > 0.15 && l.cx() < 0.85)
                // Size badges and record banners sit in the same band but aren't tags.
                .filter(|l| !matches!(l.upper().trim(), "XXS" | "XS" | "XL" | "XXL") && !l.upper().contains("LUCKY POK") && !l.upper().contains("RECORD"))
                .map(|l| l.text.clone())
                .collect();
        }
    }

    // Candy: lower half; "X CANDY" on one line or "X" above "CANDY". The column moves when the
    // page has a mega-energy counter, so match by text rather than position.
    // Below the top ~22% (where "+3 CANDY" fly-ins appear after a catch); on a scrolled page the
    // candy row moves up to ~30%.
    // The "+3 CANDY" fly-ins only appear on an unscrolled page, where the CP is visible; when the
    // page is scrolled the candy row itself can be near the top.
    let top_cut = if p.cp.is_some() { 0.22 } else { 0.0 };
    let mid = |l: &&Line| l.t > top_cut && l.cx() > 0.3;
    for l in lines.iter().filter(mid) {
        let u = l.upper();
        if let Some(name) = u.strip_suffix(" CANDY") {
            p.candy = Some(name.trim().to_string());
            break;
        }
        if u == "CANDY" {
            // The species word directly above "CANDY" in the same column (not the count next to it).
            if let Some(above) = lines
                .iter()
                .filter(mid)
                .filter(|a| a.b <= l.t + 0.006 && a.b > l.t - 0.03 && (a.cx() - l.cx()).abs() < 0.1)
                .filter(|a| a.text.chars().any(|c| c.is_alphabetic()))
                .max_by(|x, y| x.b.total_cmp(&y.b))
            {
                p.candy = Some(above.upper().trim().to_string());
                break;
            }
        }
    }

    // Stardust cost: first plausible number on the POWER UP row, right of the label.
    // ML Kit sometimes drops the space ("POWERUP").
    if let Some(pu) = lines.iter().find(|l| l.upper().replace(' ', "").contains("POWERUP")) {
        let mut row: Vec<&Line> = lines.iter().filter(|l| l.l > pu.r && (l.cy() - pu.cy()).abs() < 0.02).collect();
        row.sort_by(|a, b| a.l.total_cmp(&b.l));
        p.stardust_cost = row.iter().filter_map(|l| digits(&l.text)).find(|v| (100..=20000).contains(v));
    }

    p.shadow = lines.iter().any(|l| l.upper().trim() == "PURIFY");

    // Catch caption: "CAUGHT AFTER DEFEATING LEADER" / "CLIFF" / place / date.
    if let Some(c) = lines.iter().find(|l| l.upper().starts_with("CAUGHT")) {
        let mut after: Vec<&Line> = lines.iter().filter(|l| l.t >= c.t - 0.003 && l.t < c.t + 0.12 && (l.l - c.l).abs() < 0.06).collect();
        after.sort_by(|a, b| a.t.total_cmp(&b.t));
        let date_idx = after.iter().position(|l| {
            let d = l.text.chars().filter(|ch| ch.is_ascii_digit()).count();
            d >= 6 && l.text.contains('/')
        });
        let body: Vec<&str> = after[..date_idx.unwrap_or(after.len())].iter().map(|l| l.text.trim()).collect();
        // Place is the first line with a comma; everything before it describes how it was caught.
        let place_idx = body.iter().position(|t| t.contains(','));
        let how_end = place_idx.unwrap_or(body.len());
        p.caught_how = Some(body[..how_end].join(" ").trim().to_string()).filter(|s| !s.is_empty());
        p.caught_place = place_idx.map(|i| body[i..].join(" "));
        p.caught_date = date_idx.map(|i| after[i].text.trim().to_string());
    }

    // Moves: left column below the GYMS & RAIDS header.
    if let Some(h) = lines.iter().find(|l| l.upper().contains("GYMS & RAIDS")) {
        // Moves end at the NEW ATTACK button.
        let end = lines.iter().filter(|l| l.upper().contains("NEW ATTACK") && l.t > h.b).map(|l| l.t).fold(2.0f32, f32::min);
        p.moves = lines
            .iter()
            .filter(|l| {
                let u = l.upper();
                l.t > h.b && l.t < end && l.l < 0.5 && !u.contains("NEW ATTACK") && !u.contains("BONUS") && !u.starts_with("CAUGHT") && u.len() > 2
                    && u.trim_start().starts_with(|c: char| c.is_alphabetic())
            })
            .map(|l| l.text.trim_end_matches(['•', '.', ' ']).to_string())
            .collect();
    }
    p
}

/// Result of resolving a page against the game data.
#[derive(Clone, Debug)]
pub struct Scan {
    pub page: DetailPage,
    pub species: &'static Species,
    pub shadow: bool,
    pub purified: bool,
    pub candidates: Vec<Candidate>,
    pub moves: Vec<String>,
}

fn candidate_species(gd: &'static GameData, page: &DetailPage, species_hint: Option<&str>) -> Vec<&'static Species> {
    let mut out: Vec<&Species> = Vec::new();
    // The appraisal caption ("This Machamp was caught…") names the real species even when
    // the Pokémon has a nickname.
    if let Some(h) = species_hint {
        out = gd.species_by_name(h);
    }
    if out.is_empty() {
        if let Some(n) = &page.name {
            out = gd.species_by_name(n);
        }
    }
    if out.is_empty() {
        if let Some(c) = &page.candy {
            // "NIDORAN P CANDY" (♀ misread) → FAMILY_NIDORAN_FEMALE.
            let c = &match crate::gamedata::nidoran(&crate::gamedata::normalize(c)).as_str() {
                "nidoranfemale" => "NIDORAN FEMALE".to_string(),
                "nidoranmale" => "NIDORAN MALE".to_string(),
                _ => c.clone(),
            };
            // "FLABÉBÉ CANDY": the families are named without accents.
            let c = &fold_accents(c);
            let family = format!("FAMILY_{}", c.replace(['.', '\''], "").replace([' ', '-'], "_"));
            out = gd.species.iter().filter(|s| s.family == family).collect();
            // Pokémon that never evolve (Sableye, Tauros, most legendaries) have no family in the
            // data: the candy is named after the species itself.
            if out.is_empty() {
                out = gd.species_by_name(c);
            }
        }
    }
    // Types narrow regional forms and nicknamed Pokémon.
    if !page.types.is_empty() {
        let want: Vec<u8> = page.types.clone();
        let filtered: Vec<&Species> = out
            .iter()
            .copied()
            .filter(|s| {
                let mut have: Vec<u8> = s.types.iter().copied().filter(|t| *t != types::NONE).collect();
                let mut w = want.clone();
                have.sort();
                w.sort();
                have == w
            })
            .collect();
        if !filtered.is_empty() {
            out = filtered;
        }
    }
    // Weight/height vs the Pokédex average: tells Gastly (0.1 kg) from Gengar (40.5 kg) when a
    // nickname hides the species. XXS…XXL stay well inside these bounds.
    let w: Option<f32> = page.weight.as_deref().and_then(|v| v.parse().ok());
    let h: Option<f32> = page.height.as_deref().and_then(|v| v.parse().ok());
    let plausible: Vec<&Species> = out
        .iter()
        .copied()
        .filter(|s| {
            let ok_w = w.is_none_or(|w| s.avg_weight_kg <= 0.0 || (0.2..=4.0).contains(&(w / s.avg_weight_kg)));
            let ok_h = h.is_none_or(|h| s.avg_height_m <= 0.0 || (0.4..=2.2).contains(&(h / s.avg_height_m)));
            ok_w && ok_h
        })
        .collect();
    if !plausible.is_empty() {
        out = plausible;
    }
    // Shadow variants are handled via the stardust factor; mega forms never appear here.
    out.retain(|s| !s.has(tag::SHADOW) && !s.has(tag::MEGA) && !s.has(tag::SUPER_MEGA));
    out
}

/// "FLABÉBÉ" → "FLABEBE" (candy names on screen keep the accents the game data drops).
fn fold_accents(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'Á' | 'À' | 'Â' | 'Ä' => 'A',
            'á' | 'à' | 'â' | 'ä' => 'a',
            'Í' | 'Ï' => 'I',
            'í' | 'ï' => 'i',
            'Ó' | 'Ö' | 'Ô' => 'O',
            'ó' | 'ö' | 'ô' => 'o',
            'Ú' | 'Ü' => 'U',
            'ú' | 'ü' => 'u',
            _ => c,
        })
        .collect()
}

/// Resolve species and IVs. Returns `None` if the page doesn't contain enough to identify them.
pub fn resolve(gd: &'static GameData, lines: &[Line]) -> Option<Scan> {
    resolve_with(gd, lines, None, None)
}

/// Like [`resolve`], with exact IVs from the appraisal bars and/or a species name from the
/// appraisal caption.
pub fn resolve_with(gd: &'static GameData, lines: &[Line], ivs: Option<[u8; 3]>, species_hint: Option<&str>) -> Option<Scan> {
    resolve_prefer(gd, lines, ivs, species_hint, None)
}

fn hides_digits(cp: u32, read: u32) -> bool {
    let (cp, read) = (cp.to_string(), read.to_string());
    let mut rest = cp.chars();
    read.len() < cp.len() && read.chars().all(|d| rest.any(|c| c == d))
}

/// Like [`resolve_with`], trying `prefer` (a species id) first when it's among the candidates:
/// the species seen moments ago on this same page. During appraisal the professor hides the type
/// row, and the caption only says "Raichu", so Raichu and Alolan Raichu can't be told apart.
pub fn resolve_prefer(gd: &'static GameData, lines: &[Line], ivs: Option<[u8; 3]>, species_hint: Option<&str>, prefer: Option<&str>) -> Option<Scan> {
    let page = read_page(lines);
    // No CP (Golbat's wings, Alolan Exeggutor's neck drawn over it): HP plus the appraisal bars or
    // the stardust cost still pin the IVs down.
    let cp = match page.cp {
        Some(c) => c,
        None if page.hp_max.is_some() && (ivs.is_some() || page.stardust_cost.is_some()) => 0,
        None => return None,
    };
    let mut species = candidate_species(gd, &page, species_hint);
    if let Some(p) = prefer {
        if let Some(i) = species.iter().position(|s| s.id == p) {
            let s = species.remove(i);
            species.insert(0, s);
        } else if let Some(ps) = gd.species(p) {
            // The size check can drop the right form (an XL Alolan Raichu weighs like a normal
            // one): the remembered species comes back if it's of the same family.
            // Never against what's visible: the types read on the page (maybe just one of two,
            // the professor covers the rest) must all be the remembered species' types.
            let types_agree = page.types.iter().all(|t| ps.types.contains(t));
            if types_agree && species.iter().any(|s| s.family == ps.family && !ps.family.is_empty()) {
                species.insert(0, ps);
            }
        }
    }
    let exact = |i: usize| ivs.map(|v| (v[i], v[i]));
    // (factor, shadow, purified) — lucky halves the cost.
    let factors: Vec<(f32, bool, bool)> = if page.lucky {
        vec![(0.5, false, false)]
    } else if page.shadow {
        vec![(1.2, true, false)]
    } else {
        vec![(1.0, false, false), (1.2, true, false), (0.9, false, true)]
    };
    // A CP partly hidden by the Pokémon ("CP257" for 2547 behind Alolan Exeggutor's neck) fits no
    // IVs: then it's read as hidden, and HP with the stardust cost pin the IVs down.
    let digits_read = page.cp;
    let fallback = cp > 0 && page.hp_max.is_some() && (ivs.is_some() || page.stardust_cost.is_some());
    for cp in std::iter::once(cp).chain(fallback.then_some(0)) {
    for &(factor, shadow, purified) in &factors {
        for s in &species {
            let level_range = page.stardust_cost.and_then(|c| {
                let l = gd.levels_for_stardust(c, factor);
                l.first().zip(l.last()).map(|(a, b)| (*a, *b))
            });
            if page.stardust_cost.is_some() && level_range.is_none() {
                continue;
            }
            let input = ScanInput {
                cp,
                hp: page.hp_max,
                level_range,
                iv_floor: if page.lucky { 12 } else { 0 },
                atk_range: exact(0),
                def_range: exact(1),
                sta_range: exact(2),
            };
            let mut candidates = ivcalc::solve(s.base, &input);
            if cp == 0 {
                if let Some(read) = digits_read {
                    candidates.retain(|c| hides_digits(ivcalc::cp(s.base, c.iv, c.level_idx), read));
                }
                // Without the CP the level stays a little open, the IVs don't: one per IV set.
                let mut seen = std::collections::HashSet::new();
                candidates.retain(|c| seen.insert((c.iv.atk, c.iv.def, c.iv.sta)));
            }
            if !candidates.is_empty() {
                let known: Vec<String> = s
                    .fast
                    .iter()
                    .chain(s.charged.iter())
                    .map(|i| gd.move_at(*i).name.clone())
                    .collect();
                let moves = page
                    .moves
                    .iter()
                    .filter_map(|m| known.iter().find(|k| normalize(k) == normalize(m)).cloned())
                    .collect();
                let page = if cp == 0 { DetailPage { cp: None, ..page } } else { page };
                return Some(Scan { page, species: s, shadow, purified, candidates, moves });
            }
        }
    }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyrillic_lookalikes() {
        // Real OCR of a Sableye page: "CР661" with a Cyrillic Р.
        let l = parse_lines("0.36 0.05 0.57 0.09\tCР661\n");
        assert_eq!(l[0].text, "CP661");
        assert_eq!(latinize("х8"), "x8");
        assert_eq!(latinize("Zlínský kraj, Veselá"), "Zlínský kraj, Veselá");
    }

    #[test]
    fn parses_lines() {
        let l = parse_lines("0.1 0.2 0.3 0.4\tCP192\nbad line\n");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].text, "CP192");
    }
}

/// What a scrolled-down detail page still shows, checked against the Pokémon OverPoke identified
/// a moment ago (short-term memory). CP/HP may be off screen; the moves, catch caption and
/// sometimes the name/candy/types remain.
#[derive(Clone, Debug)]
pub struct Scrolled {
    pub page: DetailPage,
    /// OverPoke name visible on the page, if any (identifies the Pokémon on its own).
    pub named: Option<crate::naming::Parsed>,
    /// Moves that belong to the remembered species.
    pub moves: Vec<String>,
    /// Nothing visible contradicts the remembered species (candy, types, moves).
    pub consistent: bool,
}

pub fn read_scrolled(gd: &'static GameData, lines: &[Line], species_id: &str) -> Option<Scrolled> {
    let s = gd.species(species_id)?;
    let page = read_page(lines);
    let candy_ok = page.candy.as_ref().is_none_or(|c| {
        let c = &fold_accents(c);
        let family = format!("FAMILY_{}", c.replace(['.', '\''], "").replace([' ', '-'], "_"));
        s.family == family || gd.species_by_name(c).iter().any(|x| x.id == s.id || (!x.family.is_empty() && x.family == s.family))
    });
    let types_ok = page.types.is_empty() || {
        let mut have: Vec<u8> = s.types.iter().copied().filter(|t| *t != types::NONE).collect();
        let mut want = page.types.clone();
        have.sort();
        want.sort();
        have == want
    };
    let pool: Vec<String> = s.fast.iter().chain(s.charged.iter()).map(|i| gd.move_at(*i).name.clone()).collect();
    let moves: Vec<String> = page.moves.iter().filter_map(|m| pool.iter().find(|k| normalize(k) == normalize(m)).cloned()).collect();
    let moves_ok = page.moves.is_empty() || !moves.is_empty();
    let named = page.name.as_deref().and_then(crate::naming::parse);
    Some(Scrolled { consistent: candy_ok && types_ok && moves_ok, page, named, moves })
}
