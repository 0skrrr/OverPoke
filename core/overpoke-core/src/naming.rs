//! OverPoke nicknames: designed to be read back by OverPoke's OCR, and searchable by purpose.
//!
//! ```text
//!  PP CWQ FDE K G3       12 characters max, plain ASCII letters/digits only
//!  │  │   │   │ └── info ≤3: PvP rank (G3 / U41), IV % + flag, or flags (S shiny, L lucky…);
//!  │  │   │   │     Scatterbug/Spewpa: Vivillon pattern code + flags (MO, COS; NP = not learned)
//!  │  │   │   └──── check character over purpose + ID + IVs → misreads are rejected
//!  │  │   └──────── IVs in hex, one char each (0–9, A=10 … F=15): FDE = 15/13/14
//!  │  └──────────── OverPoke ID: 3 chars Crockford base32 (no I L O U)
//!  └─────────────── purpose letter, doubled: no Pokémon name starts with a doubled letter, so
//!                   the game's prefix search "PP" finds exactly the PvP keepers
//! ```
//! Purposes: PP PvP · RR raid · HH hundo/nundo · CC collection · TT trade · BB buddy ·
//! XX transfer · QQ undecided. The user pastes the name; OverPoke only puts it on the clipboard.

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
    /// A legendary or mythical species (Pokédex data, not the user's tags): kept for the
    /// collection when it has no other use. No letter in the name.
    pub const LEGENDARY: u32 = 32;
    /// A Scatterbug/Spewpa whose Vivillon pattern the user has no other of (or one OverPoke
    /// hasn't learned, likely new): kept for the collection when it has no other use.
    pub const PATTERN_KEEP: u32 = 64;
    /// Bits 8–12: the Vivillon pattern, 1 + index into `vivillon::PATTERNS`, or
    /// `PATTERN_UNKNOWN` for an icon that matches none learned. Written as its two-letter code.
    pub const PATTERN_SHIFT: u32 = 8;
    pub const PATTERN_MASK: u32 = 0x1F << PATTERN_SHIFT;
    pub const PATTERN_UNKNOWN: u32 = 21;

    /// Order when not all fit: Shiny, Event, Shadow, Lucky, pUrified.
    pub(super) const LETTERS: [(u32, char); 5] = [(SHINY, 'S'), (EVENT, 'E'), (SHADOW, 'D'), (LUCKY, 'L'), (PURIFIED, 'U')];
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

/// A shadow at or above this IV % (and not already PvP / raid) is kept for the collection (CC).
pub const SHADOW_KEEP_PCT: u8 = 80;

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

/// The user's thresholds for the automatic purpose (Capture → Nicknames in the app).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// IV % below this → XX (transfer / trade away). Default 60.
    pub xx_below_pct: u8,
    /// IV % at or above this → RR (raid attacker). Default 91 (41/45).
    pub raid_min_pct: u8,
    /// Great/Ultra League rank at or below this → PP. Default 50.
    pub pvp_rank_limit: u16,
    /// Shiny / lucky / shadow / purified / event Pokémon become CC (collection) instead of XX.
    pub keep_special: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { xx_below_pct: 60, raid_min_pct: 91, pvp_rank_limit: PVP_RANK_LIMIT, keep_special: true }
    }
}

/// Automatic purpose with the default thresholds. Trade and Buddy are only chosen by the user.
pub fn auto_purpose(input: &NameInput) -> Purpose {
    auto_purpose_with(input, &Rules::default())
}

/// Automatic purpose, in priority order: hundo/nundo → only one of its Vivillon pattern → good PvP rank → raid IV → special
/// (if kept) → below the XX threshold → undecided.
pub fn auto_purpose_with(input: &NameInput, r: &Rules) -> Purpose {
    let iv = input.iv;
    let total = iv.atk as u32 + iv.def as u32 + iv.sta as u32;
    let pct = total as f32 * 100.0 / 45.0;
    let pvp = |rank: Option<u16>| rank.is_some_and(|rank| rank <= r.pvp_rank_limit);
    // The pattern alone isn't special; being the only one of its pattern is (PATTERN_KEEP).
    // Shadows are common (every Rocket catch): only a good one (≥ SHADOW_KEEP_PCT) is kept for
    // the collection; a poor shadow is judged on its IVs like any other.
    let mut special_flags = input.flags & !flag::PATTERN_MASK;
    if pct < SHADOW_KEEP_PCT as f32 {
        special_flags &= !flag::SHADOW;
    }
    let special = special_flags != 0;
    if total == 45 || total == 0 {
        Purpose::Hundo
    } else if input.flags & flag::PATTERN_KEEP != 0 {
        // The only Scatterbug/Spewpa of its Vivillon pattern: the collection comes first.
        Purpose::Collection
    } else if pvp(input.great_rank) || pvp(input.ultra_rank) {
        Purpose::Pvp
    } else if pct >= r.raid_min_pct as f32 {
        Purpose::Raid
    } else if special && r.keep_special {
        Purpose::Collection
    } else if pct < r.xx_below_pct as f32 {
        Purpose::Transfer
    } else if special {
        Purpose::Collection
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
    let l = purpose.letter();
    let fixed = format!("{l}{id}{}{}{}", hex(input.iv.atk), hex(input.iv.def), hex(input.iv.sta));
    let total = input.iv.atk as u32 + input.iv.def as u32 + input.iv.sta as u32;
    let pct = ((total * 100 + 22) / 45).min(99);
    let flags = flags_str(input.flags);
    let pattern = (input.flags & flag::PATTERN_MASK) >> flag::PATTERN_SHIFT;
    let pattern_code = match pattern {
        0 => None,
        flag::PATTERN_UNKNOWN => Some("NP"),
        p => crate::vivillon::PATTERNS.get(p as usize - 1).map(|p| p.1),
    };
    let info = match (pattern_code, purpose) {
        // Scatterbug / Spewpa: the Vivillon pattern says more than the IV % or a PvP rank.
        (Some(code), _) => format!("{code}{flags}"),
        (None, Purpose::Pvp) => [(input.great_rank, 'G'), (input.ultra_rank, 'U')]
            .into_iter()
            .filter_map(|(r, c)| r.filter(|r| *r <= 99).map(|r| (r, c)))
            .min()
            .map(|(r, c)| format!("{c}{r}"))
            .unwrap_or_default(),
        // FFF / 000 already says hundo / nundo: spend the room on flags.
        (None, Purpose::Hundo | Purpose::Collection) => flags,
        (None, _) => format!("{pct:02}{flags}"),
    };
    let name = format!("{l}{}{}{}", &fixed[1..], check(&fixed), fit(info, 3));
    fit(format!("{l}{name}"), MAX_LEN)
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
    if chars.len() < 9 {
        return None;
    }
    // The doubled purpose letter must read the same twice.
    let purpose = match (Purpose::from_letter(chars[0]), Purpose::from_letter(chars[1])) {
        (Some(a), Some(b)) if a == b => a,
        _ => return parse_v1(&chars),
    };
    let id_str: String = chars[2..5].iter().collect();
    let oid = pokeid::decode(&id_str)?;
    let id_canon: String = pokeid::encode(oid)?.iter().collect();
    let iv_digit = |c: char| -> Option<u8> {
        let c = if c == 'O' { '0' } else { c };
        c.to_digit(16).map(|d| d as u8)
    };
    let iv = Ivs { atk: iv_digit(chars[5])?, def: iv_digit(chars[6])?, sta: iv_digit(chars[7])? };
    let fixed = format!("{}{id_canon}{}{}{}", purpose.letter(), hex(iv.atk), hex(iv.def), hex(iv.sta));
    let got = if chars[8] == 'O' { '0' } else { chars[8] };
    (got == check(&fixed)).then_some(Parsed { oid, iv, purpose }).or_else(|| parse_v1(&chars))
}

/// A name whose purpose letters the user changed by hand ("XX015DFB587" → "QQ015DFB587"): the
/// check character still matches the original purpose. Returns the ID/IVs with the purpose as
/// written. The caller must confirm it against the saved Pokémon (same ID *and* same IVs),
/// because trying every purpose makes a lucky misread 8× likelier than with `parse`.
pub fn parse_edited(nickname: &str) -> Option<Parsed> {
    if parse(nickname).is_some() {
        return None;
    }
    let chars: Vec<char> = nickname.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    if chars.len() < 9 {
        return None;
    }
    let written = match (Purpose::from_letter(chars[0]), Purpose::from_letter(chars[1])) {
        (Some(a), Some(b)) if a == b => a,
        _ => return None,
    };
    Purpose::ALL.iter().filter(|p| **p != written).find_map(|p| {
        let mut c = chars.clone();
        c[0] = p.letter();
        c[1] = p.letter();
        parse(&c.iter().collect::<String>()).map(|x| Parsed { purpose: written, ..x })
    })
}

/// The first layout (25 Nov 2026, briefly installed): `<ID><IVs><purpose><check><info>`.
fn parse_v1(chars: &[char]) -> Option<Parsed> {
    if chars.len() < 8 {
        return None;
    }
    let oid = pokeid::decode(&chars[0..3].iter().collect::<String>())?;
    let id_canon: String = pokeid::encode(oid)?.iter().collect();
    let d = |c: char| (if c == 'O' { '0' } else { c }).to_digit(16).map(|v| v as u8);
    let iv = Ivs { atk: d(chars[3])?, def: d(chars[4])?, sta: d(chars[5])? };
    let purpose = Purpose::from_letter(chars[6])?;
    let fixed = format!("{id_canon}{}{}{}{}", hex(iv.atk), hex(iv.def), hex(iv.sta), purpose.letter());
    let got = if chars[7] == 'O' { '0' } else { chars[7] };
    (got == check(&fixed)).then_some(Parsed { oid, iv, purpose })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(a: u8, d: u8, s: u8, g: Option<u16>, u: Option<u16>, flags: u32) -> NameInput {
        NameInput { iv: Ivs { atk: a, def: d, sta: s }, great_rank: g, ultra_rank: u, flags, oid: 13_207 }
    }

    #[test]
    fn vivillon_pattern() {
        let modern = 11 << flag::PATTERN_SHIFT;
        // A duplicate pattern: the pattern is written, but the IVs decide (here XX).
        let dup = input(5, 3, 12, None, None, modern);
        assert_eq!(auto_purpose(&dup), Purpose::Transfer);
        let n = build(Purpose::Transfer, &dup);
        assert!(n.starts_with("XX") && n.ends_with("MO") && n.len() <= 12, "{n}");
        assert!(parse(&n).is_some(), "{n}");
        // The only Modern (or an unlearned pattern): collection, shiny letter after the code.
        let only = input(5, 3, 12, Some(3), None, modern | flag::PATTERN_KEEP | flag::SHINY);
        assert_eq!(auto_purpose(&only), Purpose::Collection);
        assert!(build(Purpose::Collection, &only).ends_with("MOS"));
        let new = input(5, 3, 12, None, None, (flag::PATTERN_UNKNOWN << flag::PATTERN_SHIFT) | flag::PATTERN_KEEP);
        assert!(build(auto_purpose(&new), &new).starts_with("CC"));
        assert!(build(auto_purpose(&new), &new).ends_with("NP"));
    }

    #[test]
    fn layout() {
        let i = input(0, 15, 15, Some(3), Some(41), 0);
        assert_eq!(auto_purpose(&i), Purpose::Pvp);
        let n = build(Purpose::Pvp, &i);
        assert!(n.starts_with("PPCWQ0FF"), "{n}");
        assert!(n.ends_with("G3"), "{n}");
        assert!(n.chars().all(|c| c.is_ascii_alphanumeric()) && n.len() <= 12, "{n}");
    }

    #[test]
    fn legendary_species_are_kept() {
        // A 69% Mew: not PvP, not raid, below the XX limit, but legendary/mythical → CC.
        let mew = input(11, 10, 10, Some(900), Some(900), flag::LEGENDARY);
        assert_eq!(auto_purpose_with(&mew, &Rules::default()), Purpose::Collection);
        // A good one still goes to its use first.
        assert_eq!(auto_purpose_with(&input(15, 14, 14, Some(900), Some(900), flag::LEGENDARY), &Rules::default()), Purpose::Raid);
        // No letter for it in the name.
        assert!(!build(Purpose::Collection, &mew).contains('G'));
    }

    #[test]
    fn shadows_kept_only_when_good() {
        let p = |a, d, s, f| auto_purpose(&input(a, d, s, Some(900), Some(900), f));
        assert_eq!(p(9, 7, 10, flag::SHADOW), Purpose::Transfer); // 58% shadow: XX
        assert_eq!(p(10, 10, 10, flag::SHADOW), Purpose::Undecided); // 67% shadow: QQ
        assert_eq!(p(12, 12, 12, flag::SHADOW), Purpose::Collection); // 80% shadow: CC
        assert_eq!(p(15, 14, 13, flag::SHADOW), Purpose::Raid); // 93%: raid first
        assert_eq!(p(9, 7, 10, flag::SHADOW | flag::SHINY), Purpose::Collection); // shiny still kept
        assert_eq!(auto_purpose(&input(0, 15, 15, Some(3), None, flag::SHADOW)), Purpose::Pvp);
    }

    #[test]
    fn purpose_changed_by_hand() {
        let i = input(15, 12, 12, None, None, 0);
        let xx = build(Purpose::Transfer, &i);
        // The user rewrote XX as QQ in the game: the strict check fails…
        let qq = format!("QQ{}", &xx[2..]);
        assert_eq!(parse(&qq), None);
        // …but it's recognised as edited, with the purpose as written.
        let e = parse_edited(&qq).unwrap();
        assert_eq!((e.oid, e.iv, e.purpose), (13_207, i.iv, Purpose::Undecided));
        // An intact name is not "edited", and a mangled ID is not accepted either way.
        assert_eq!(parse_edited(&xx), None);
        assert_eq!(parse_edited(&format!("QQ{}", &xx[2..].replace('C', "D"))), None);
    }

    #[test]
    fn purposes() {
        let hundo = input(15, 15, 15, None, None, flag::SHINY);
        assert_eq!(auto_purpose(&hundo), Purpose::Hundo);
        let h = build(Purpose::Hundo, &hundo);
        assert!(h.starts_with("HHCWQFFF") && h.ends_with('S'), "{h}");
        let raid = input(15, 14, 13, Some(2000), Some(900), 0);
        assert_eq!(auto_purpose(&raid), Purpose::Raid);
        assert!(build(Purpose::Raid, &raid).ends_with("93"));
        let event_shiny = input(5, 3, 12, None, None, flag::SHINY | flag::EVENT);
        assert_eq!(auto_purpose(&event_shiny), Purpose::Collection);
        assert!(build(Purpose::Collection, &event_shiny).starts_with("CCCWQ53C"));
        assert_eq!(auto_purpose(&input(2, 5, 7, Some(3000), Some(3000), 0)), Purpose::Transfer);
    }

    #[test]
    fn user_thresholds() {
        // "Anything under 90% is XX."
        let r = Rules { xx_below_pct: 90, ..Rules::default() };
        let p = |a, d, s, f| auto_purpose_with(&input(a, d, s, None, None, f), &r);
        assert_eq!(p(13, 13, 13, 0), Purpose::Transfer); // 86.7%
        assert_eq!(p(14, 13, 13, 0), Purpose::Transfer); // 88.9%
        assert_eq!(p(14, 13, 14, 0), Purpose::Raid); // 91.1% ≥ raid threshold
        assert_eq!(p(5, 3, 12, flag::SHINY), Purpose::Collection); // special kept
        let strict = Rules { xx_below_pct: 90, raid_min_pct: 95, ..Rules::default() };
        assert_eq!(auto_purpose_with(&input(14, 13, 14, None, None, 0), &strict), Purpose::Undecided); // 91%: between
        let no_keep = Rules { keep_special: false, ..r };
        assert_eq!(auto_purpose_with(&input(5, 3, 12, None, None, flag::SHINY), &no_keep), Purpose::Transfer);
        // A good PvP rank wins over a low IV %.
        assert_eq!(auto_purpose_with(&input(0, 15, 15, Some(3), None, 0), &r), Purpose::Pvp);
    }

    #[test]
    fn every_name_fits_and_round_trips() {
        for oid in [0u16, 1, 999, 13_207, pokeid::MAX_ID] {
            for &(a, d, s) in &[(0, 0, 0), (15, 15, 15), (0, 15, 15), (7, 11, 3)] {
                for p in Purpose::ALL {
                    let i = NameInput { iv: Ivs { atk: a, def: d, sta: s }, great_rank: Some(12), ultra_rank: Some(345), flags: 31, oid };
                    let n = build(p, &i);
                    assert!(n.len() <= 12 && n.is_ascii(), "{n}");
                    assert_eq!(&n[..2], format!("{0}{0}", p.letter()), "{n}");
                    assert_eq!(parse(&n), Some(Parsed { oid, iv: i.iv, purpose: p }), "{n}");
                }
            }
        }
    }

    /// The search prefix must never collide with a Pokémon name.
    #[test]
    fn purpose_prefix_is_unique() {
        let g = crate::gamedata::embedded().unwrap();
        for p in Purpose::ALL {
            let prefix = format!("{0}{0}", p.letter()).to_lowercase();
            assert!(!g.species.iter().any(|s| s.name.to_lowercase().starts_with(&prefix)), "{prefix}");
        }
    }

    #[test]
    fn ocr_noise() {
        let n = build(Purpose::Raid, &input(15, 14, 13, None, None, 0));
        let p = parse(&n).unwrap();
        assert_eq!(parse(&format!("{} {}", &n[..5], &n[5..])), Some(p));
        assert_eq!(parse(&n.to_lowercase()), Some(p));
        let with_zero = build(Purpose::Pvp, &input(0, 15, 15, Some(3), None, 0));
        assert!(parse(&with_zero.replacen('0', "O", 1)).is_some());
        let mut bad: Vec<char> = n.chars().collect();
        bad[6] = if bad[6] == 'E' { 'D' } else { 'E' };
        assert_eq!(parse(&bad.into_iter().collect::<String>()), None);
        // A name from the first layout still reads.
        assert_eq!(parse("000FDEPTG40"), Some(Parsed { oid: 0, iv: Ivs { atk: 15, def: 13, sta: 14 }, purpose: Purpose::Pvp }));
        assert_eq!(parse("Swadloon"), None);
        assert_eq!(parse("SE"), None);
    }
}
