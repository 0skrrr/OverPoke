//! OverPoke nicknames: designed to be read back by OverPoke's OCR, not by eye.
//!
//! ```text
//!  CWQ 0FF P K G3U4      12 characters max, plain ASCII letters/digits only
//!  │   │   │ │ └── info ≤4: PvP ranks (G3U4), IV % (93), hundo (100), flags (S shiny, L lucky…)
//!  │   │   │ └──── check character over the first 7 → OCR misreads are rejected, not mismatched
//!  │   │   └────── purpose: P PvP · R raid · H hundo · C collection · T trade · B buddy · X transfer · Q undecided
//!  │   └────────── IVs in hex, one char each (0–9, A=10 … F=15): 0FF = 0/15/15
//!  └────────────── OverPoke ID: 3 chars Crockford base32 (no I L O U)
//! ```
//! Every part sits at a fixed position, so reading needs no guessing. The user pastes the name;
//! OverPoke only puts it on the clipboard.

use crate::ivcalc::Ivs;
use crate::pokeid;

pub const MAX_LEN: usize = 12;
const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Pvp,
    Raid,
    Hundo,
    Collection,
    Trade,
    Buddy,
    Transfer,
    Undecided,
}

impl Purpose {
    pub const ALL: [Purpose; 8] = [
        Purpose::Pvp,
        Purpose::Raid,
        Purpose::Hundo,
        Purpose::Collection,
        Purpose::Trade,
        Purpose::Buddy,
        Purpose::Transfer,
        Purpose::Undecided,
    ];

    pub fn letter(self) -> char {
        match self {
            Purpose::Pvp => 'P',
            Purpose::Raid => 'R',
            Purpose::Hundo => 'H',
            Purpose::Collection => 'C',
            Purpose::Trade => 'T',
            Purpose::Buddy => 'B',
            Purpose::Transfer => 'X',
            Purpose::Undecided => 'Q',
        }
    }

    pub fn from_letter(c: char) -> Option<Purpose> {
        Purpose::ALL.into_iter().find(|p| p.letter() == c.to_ascii_uppercase())
    }

    pub fn name(self) -> &'static str {
        match self {
            Purpose::Pvp => "PvP",
            Purpose::Raid => "Raid",
            Purpose::Hundo => "Hundo",
            Purpose::Collection => "Collection",
            Purpose::Trade => "Trade",
            Purpose::Buddy => "Buddy",
            Purpose::Transfer => "Transfer",
            Purpose::Undecided => "Undecided",
        }
    }
}

/// Special qualities, written as letters in the info part.
pub mod flag {
    pub const LUCKY: u32 = 1;
    pub const SHADOW: u32 = 2;
    pub const PURIFIED: u32 = 4;
    pub const SHINY: u32 = 8;
    pub const EVENT: u32 = 16;

    pub(super) const LETTERS: [(u32, char); 5] = [(SHINY, 'S'), (LUCKY, 'L'), (SHADOW, 'D'), (PURIFIED, 'U'), (EVENT, 'E')];
}

#[derive(Clone, Copy, Debug)]
pub struct NameInput {
    pub iv: Ivs,
    /// Great / Ultra League rank (1 = best), if the Pokémon can be used there.
    pub great_rank: Option<u16>,
    pub ultra_rank: Option<u16>,
    pub flags: u32,
    pub oid: u16,
}

/// PvP ranks at or below this count as a PvP keeper.
pub const PVP_RANK_LIMIT: u16 = 50;

fn hex(v: u8) -> char {
    char::from_digit(v.min(15) as u32, 16).unwrap_or('0').to_ascii_uppercase()
}

/// Check character over the fixed part (ID + IVs + purpose): position-weighted sum mod 32.
fn check(fixed: &str) -> char {
    let sum: u32 = fixed.chars().enumerate().map(|(i, c)| (i as u32 + 1) * (c as u32)).sum();
    CROCKFORD[(sum % 32) as usize] as char
}

/// Automatic purpose. Trade and Buddy are only ever chosen by the user.
pub fn auto_purpose(input: &NameInput) -> Purpose {
    let iv = input.iv;
    let total = iv.atk as u32 + iv.def as u32 + iv.sta as u32;
    let pvp = |r: Option<u16>| r.is_some_and(|r| r <= PVP_RANK_LIMIT);
    if total == 45 || total == 0 {
        Purpose::Hundo
    } else if pvp(input.great_rank) || pvp(input.ultra_rank) {
        Purpose::Pvp
    } else if total >= 41 {
        Purpose::Raid
    } else if input.flags != 0 {
        Purpose::Collection
    } else if total <= 27 {
        Purpose::Transfer
    } else {
        Purpose::Undecided
    }
}

fn flags_str(flags: u32) -> String {
    flag::LETTERS.iter().filter(|(f, _)| flags & f != 0).map(|(_, g)| *g).collect()
}

fn fit(s: String, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Build the nickname for a purpose. Always ≤ 12 characters, ASCII only.
pub fn build(purpose: Purpose, input: &NameInput) -> String {
    let id: String = pokeid::encode(input.oid).map(|c| c.iter().collect()).unwrap_or_else(|| "000".into());
    let fixed = format!("{id}{}{}{}{}", hex(input.iv.atk), hex(input.iv.def), hex(input.iv.sta), purpose.letter());
    let total = input.iv.atk as u32 + input.iv.def as u32 + input.iv.sta as u32;
    let pct = ((total * 100 + 22) / 45).min(99);
    let flags = flags_str(input.flags);
    let info = match purpose {
        Purpose::Pvp => {
            let mut parts: Vec<(u16, char)> = [(input.great_rank, 'G'), (input.ultra_rank, 'U')]
                .into_iter()
                .filter_map(|(r, c)| r.filter(|r| *r <= 999).map(|r| (r, c)))
                .collect();
            parts.sort();
            let mut p = String::new();
            for (r, c) in parts {
                let s = format!("{c}{r}");
                if p.len() + s.len() <= 4 {
                    p.push_str(&s);
                }
            }
            p
        }
        Purpose::Hundo => format!("{}{flags}", if total == 0 { "000" } else { "100" }),
        Purpose::Collection => flags,
        _ => format!("{pct:02}{flags}"),
    };
    let name = format!("{fixed}{}{}", check(&fixed), fit(info, 4));
    fit(name, MAX_LEN)
}

/// What OverPoke reads back from a nickname on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub oid: u16,
    pub iv: Ivs,
    pub purpose: Purpose,
}

/// Read an OverPoke nickname (OCR output). Returns `None` unless the check character matches,
/// so a misread never points at the wrong Pokémon. OCR look-alikes (O→0, I/L→1) are repaired
/// in the ID; hex IVs accept O→0.
pub fn parse(nickname: &str) -> Option<Parsed> {
    let chars: Vec<char> = nickname.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    if chars.len() < 8 {
        return None;
    }
    let id_str: String = chars[0..3].iter().collect();
    let oid = pokeid::decode(&id_str)?;
    let id_canon: String = pokeid::encode(oid)?.iter().collect();
    let iv_digit = |c: char| -> Option<u8> {
        let c = if c == 'O' { '0' } else { c };
        c.to_digit(16).map(|d| d as u8)
    };
    let iv = Ivs { atk: iv_digit(chars[3])?, def: iv_digit(chars[4])?, sta: iv_digit(chars[5])? };
    let purpose = Purpose::from_letter(chars[6])?;
    let fixed = format!("{id_canon}{}{}{}{}", hex(iv.atk), hex(iv.def), hex(iv.sta), purpose.letter());
    let want = check(&fixed);
    let got = if chars[7] == 'O' { '0' } else { chars[7] };
    (got == want).then_some(Parsed { oid, iv, purpose })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(a: u8, d: u8, s: u8, g: Option<u16>, u: Option<u16>, flags: u32) -> NameInput {
        NameInput { iv: Ivs { atk: a, def: d, sta: s }, great_rank: g, ultra_rank: u, flags, oid: 13_207 }
    }

    #[test]
    fn layout() {
        let i = input(0, 15, 15, Some(3), Some(41), 0);
        assert_eq!(auto_purpose(&i), Purpose::Pvp);
        let n = build(Purpose::Pvp, &i);
        assert!(n.starts_with("CWQ0FFP"), "{n}");
        assert!(n.ends_with("G3"), "{n}"); // U41 doesn't fit after G3 in 4 chars
        assert!(n.chars().all(|c| c.is_ascii_alphanumeric()) && n.len() <= 12, "{n}");
    }

    #[test]
    fn purposes() {
        let hundo = input(15, 15, 15, None, None, flag::SHINY);
        assert_eq!(auto_purpose(&hundo), Purpose::Hundo);
        assert!(build(Purpose::Hundo, &hundo).ends_with("100S"));
        let raid = input(15, 14, 13, Some(2000), Some(900), 0);
        assert_eq!(auto_purpose(&raid), Purpose::Raid);
        assert!(build(Purpose::Raid, &raid).ends_with("93"));
        let event_shiny = input(5, 3, 12, None, None, flag::SHINY | flag::EVENT);
        assert_eq!(auto_purpose(&event_shiny), Purpose::Collection);
        assert!(build(Purpose::Collection, &event_shiny).starts_with("CWQ53CC"));
        assert_eq!(auto_purpose(&input(2, 5, 7, Some(3000), Some(3000), 0)), Purpose::Transfer);
    }

    #[test]
    fn every_name_fits_and_round_trips() {
        for oid in [0u16, 1, 999, 13_207, pokeid::MAX_ID] {
            for &(a, d, s) in &[(0, 0, 0), (15, 15, 15), (0, 15, 15), (7, 11, 3)] {
                for p in Purpose::ALL {
                    let i = NameInput { iv: Ivs { atk: a, def: d, sta: s }, great_rank: Some(12), ultra_rank: Some(345), flags: 31, oid };
                    let n = build(p, &i);
                    assert!(n.len() <= 12 && n.is_ascii(), "{n}");
                    assert_eq!(parse(&n), Some(Parsed { oid, iv: i.iv, purpose: p }), "{n}");
                }
            }
        }
    }

    #[test]
    fn ocr_noise() {
        let n = build(Purpose::Raid, &input(15, 14, 13, None, None, 0));
        let p = parse(&n).unwrap();
        // Spaces / dots that OCR sometimes inserts are ignored; O read for 0 in the IVs is repaired.
        assert_eq!(parse(&format!("{} {}", &n[..3], &n[3..])), Some(p));
        let with_zero = build(Purpose::Pvp, &input(0, 15, 15, Some(3), None, 0));
        assert!(parse(&with_zero.replacen('0', "O", 1)).is_some());
        // A real misread (one IV char wrong) is rejected by the check character.
        let mut bad: Vec<char> = n.chars().collect();
        bad[4] = if bad[4] == 'E' { 'D' } else { 'E' };
        assert_eq!(parse(&bad.into_iter().collect::<String>()), None);
        // Ordinary nicknames don't parse.
        assert_eq!(parse("Swadloon"), None);
        assert_eq!(parse("SE"), None);
    }
}

