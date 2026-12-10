//! Game data: species, moves, type chart, multipliers, power-up costs.
//!
//! Built offline by `overpoke-tools import` from
//! - PvPoke `gamemaster.json` (MIT): species, forms, movesets, PvP move stats
//! - the PokeMiners game-master dump: PvE move stats, type chart, weather, settings
//!
//! and stored in a compact little-endian binary (`assets/gamedata.bin`) embedded in the app.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::ivcalc::BaseStats;
use crate::types::{Chart, TYPE_COUNT};

const MAGIC: &[u8; 4] = b"OPG2";

/// Species tags (bit flags).
pub mod tag {
    pub const SHADOW: u32 = 1 << 0;
    pub const SHADOW_ELIGIBLE: u32 = 1 << 1;
    pub const LEGENDARY: u32 = 1 << 2;
    pub const MYTHICAL: u32 = 1 << 3;
    pub const ULTRA_BEAST: u32 = 1 << 4;
    pub const MEGA: u32 = 1 << 5;
    pub const SUPER_MEGA: u32 = 1 << 6;
    pub const ALOLAN: u32 = 1 << 7;
    pub const GALARIAN: u32 = 1 << 8;
    pub const HISUIAN: u32 = 1 << 9;
    pub const PALDEAN: u32 = 1 << 10;
    pub const REGIONAL: u32 = 1 << 11;
    pub const STARTER: u32 = 1 << 12;
    pub const UNTRADEABLE: u32 = 1 << 13;
    pub const WILD_LEGENDARY: u32 = 1 << 14;

    pub const NAMES: [(&str, u32); 15] = [
        ("shadow", SHADOW),
        ("shadoweligible", SHADOW_ELIGIBLE),
        ("legendary", LEGENDARY),
        ("mythical", MYTHICAL),
        ("ultrabeast", ULTRA_BEAST),
        ("mega", MEGA),
        ("supermega", SUPER_MEGA),
        ("alolan", ALOLAN),
        ("galarian", GALARIAN),
        ("hisuian", HISUIAN),
        ("paldean", PALDEAN),
        ("regional", REGIONAL),
        ("starter", STARTER),
        ("untradeable", UNTRADEABLE),
        ("wildlegendary", WILD_LEGENDARY),
    ];
}

#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    /// PvPoke id, e.g. `machamp`, `machamp_shadow`, `raichu_alolan`.
    pub id: String,
    /// Display name, e.g. `Raichu (Alolan)`.
    pub name: String,
    pub dex: u16,
    pub base: BaseStats,
    pub types: [u8; 2],
    pub fast: Vec<u16>,
    pub charged: Vec<u16>,
    /// Elite / legacy moves (subset of fast + charged).
    pub elite: Vec<u16>,
    pub tags: u32,
    /// Family id, e.g. `FAMILY_MACHOP`.
    pub family: String,
    /// Pre-evolution species id, or empty.
    pub parent: String,
    pub buddy_km: u8,
    pub third_move_cost: u32,
    pub released: bool,
    /// Pokédex average weight/height (0 if unknown). Individual Pokémon vary around these
    /// (XXS…XXL), which helps tell evolutions apart when a nickname hides the species.
    pub avg_weight_kg: f32,
    pub avg_height_m: f32,
}

impl Species {
    pub fn has(&self, t: u32) -> bool {
        self.tags & t != 0
    }
}

/// Raid / gym move stats.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PveMove {
    pub power: u16,
    /// Positive for fast moves (energy gained), negative for charged moves (energy spent).
    pub energy_delta: i16,
    pub duration_ms: u16,
    pub window_start_ms: u16,
    pub window_end_ms: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    /// e.g. `COUNTER`, `DYNAMIC_PUNCH`.
    pub id: String,
    pub name: String,
    pub typ: u8,
    pub is_fast: bool,
    pub pvp_power: u16,
    /// Fast: energy gained. Charged: energy cost.
    pub pvp_energy: u8,
    /// Fast moves: duration in turns (1 turn = 0.5 s).
    pub pvp_turns: u8,
    /// 0..=1. Probability the stat-stage changes apply.
    pub buff_chance: f32,
    /// [attack, defense] stage change on the user.
    pub buff_self: [i8; 2],
    /// [attack, defense] stage change on the opponent.
    pub buff_opp: [i8; 2],
    pub pve: Option<PveMove>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Multipliers {
    pub stab: f32,
    pub pvp_bonus: f32,
    pub shadow_atk: f32,
    pub shadow_def: f32,
    pub weather: f32,
    /// Attack bonus per friendship level 0 (none) … 4 (best).
    pub friendship: [f32; 5],
}

#[derive(Debug)]
pub struct GameData {
    /// Source description + timestamps.
    pub source: String,
    /// Stardust cost per whole level (index 0 = powering up from level 1 / 1.5).
    pub stardust_cost: Vec<u32>,
    pub candy_cost: Vec<u16>,
    /// XL candy cost per whole level, starting at level 40.
    pub xl_candy_cost: Vec<u16>,
    pub chart: Chart,
    /// Weather condition → boosted types.
    pub weather: Vec<(String, Vec<u8>)>,
    pub mult: Multipliers,
    pub species: Vec<Species>,
    pub moves: Vec<Move>,
    idx: OnceLock<Indexes>,
}

impl GameData {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source: String,
        stardust_cost: Vec<u32>,
        candy_cost: Vec<u16>,
        xl_candy_cost: Vec<u16>,
        chart: Chart,
        weather: Vec<(String, Vec<u8>)>,
        mult: Multipliers,
        species: Vec<Species>,
        moves: Vec<Move>,
    ) -> Self {
        Self { source, stardust_cost, candy_cost, xl_candy_cost, chart, weather, mult, species, moves, idx: OnceLock::new() }
    }

    pub fn species(&self, id: &str) -> Option<&Species> {
        self.indexes().species.get(id).map(|&i| &self.species[i])
    }

    pub fn move_(&self, id: &str) -> Option<&Move> {
        self.indexes().moves.get(id).map(|&i| &self.moves[i as usize])
    }

    pub fn move_at(&self, idx: u16) -> &Move {
        &self.moves[idx as usize]
    }

    /// All species/forms whose display name matches an OCR'd name.
    /// Matching ignores case, spaces and punctuation ("Mr. Mime" == "mrmime").
    pub fn species_by_name(&self, name: &str) -> Vec<&Species> {
        let key = nidoran(&normalize(name));
        self.species.iter().filter(|s| normalize(base_name(&s.name)) == key || (key == "nidoran" && normalize(base_name(&s.name)).starts_with("nidoran"))).collect()
    }

    /// Types boosted by a weather condition (e.g. "CLEAR", "RAINY").
    pub fn weather_types(&self, condition: &str) -> &[u8] {
        self.weather
            .iter()
            .find(|(w, _)| w.eq_ignore_ascii_case(condition))
            .map(|(_, t)| t.as_slice())
            .unwrap_or(&[])
    }

    /// Possible half-level indices for an observed power-up stardust cost.
    /// `factor` is 1.0 normally, 1.2 shadow, 0.9 purified, 0.5 lucky.
    pub fn levels_for_stardust(&self, cost: u32, factor: f32) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, c) in self.stardust_cost.iter().enumerate() {
            let adjusted = (*c as f32 * factor).round() as u32;
            // The game rounds shadow/purified costs; allow ±1% slack for that.
            if adjusted.abs_diff(cost) <= (cost / 100).max(1) {
                out.push((i * 2) as u8);
                out.push((i * 2 + 1) as u8);
            }
        }
        out
    }

    fn indexes(&self) -> &Indexes {
        self.idx.get_or_init(|| Indexes {
            species: self.species.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect(),
            moves: self.moves.iter().enumerate().map(|(i, m)| (m.id.clone(), i as u16)).collect(),
        })
    }

    // ---------- binary format ----------

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = W(Vec::with_capacity(256 * 1024));
        w.0.extend_from_slice(MAGIC);
        w.str(&self.source);
        w.u32s(&self.stardust_cost);
        w.u16s(&self.candy_cost);
        w.u16s(&self.xl_candy_cost);
        for row in &self.chart {
            for v in row {
                w.f32(*v);
            }
        }
        w.u16(self.weather.len() as u16);
        for (name, types) in &self.weather {
            w.str(name);
            w.bytes(types);
        }
        let m = &self.mult;
        for v in [m.stab, m.pvp_bonus, m.shadow_atk, m.shadow_def, m.weather] {
            w.f32(v);
        }
        for v in m.friendship {
            w.f32(v);
        }
        w.u32(self.moves.len() as u32);
        for mv in &self.moves {
            w.str(&mv.id);
            w.str(&mv.name);
            w.u8(mv.typ);
            w.u8(mv.is_fast as u8);
            w.u16(mv.pvp_power);
            w.u8(mv.pvp_energy);
            w.u8(mv.pvp_turns);
            w.f32(mv.buff_chance);
            for v in mv.buff_self.iter().chain(mv.buff_opp.iter()) {
                w.u8(*v as u8);
            }
            match mv.pve {
                None => w.u8(0),
                Some(p) => {
                    w.u8(1);
                    w.u16(p.power);
                    w.u16(p.energy_delta as u16);
                    w.u16(p.duration_ms);
                    w.u16(p.window_start_ms);
                    w.u16(p.window_end_ms);
                }
            }
        }
        w.u32(self.species.len() as u32);
        for s in &self.species {
            w.str(&s.id);
            w.str(&s.name);
            w.u16(s.dex);
            w.u16(s.base.atk);
            w.u16(s.base.def);
            w.u16(s.base.sta);
            w.u8(s.types[0]);
            w.u8(s.types[1]);
            w.u16s(&s.fast);
            w.u16s(&s.charged);
            w.u16s(&s.elite);
            w.u32(s.tags);
            w.str(&s.family);
            w.str(&s.parent);
            w.u8(s.buddy_km);
            w.u32(s.third_move_cost);
            w.u8(s.released as u8);
            w.f32(s.avg_weight_kg);
            w.f32(s.avg_height_m);
        }
        w.0
    }

    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        let mut r = R { b, p: 0 };
        if r.take(4)? != MAGIC {
            return None;
        }
        let source = r.str()?;
        let stardust_cost = r.u32s()?;
        let candy_cost = r.u16s()?;
        let xl_candy_cost = r.u16s()?;
        let mut chart = [[0f32; TYPE_COUNT]; TYPE_COUNT];
        for row in chart.iter_mut() {
            for v in row.iter_mut() {
                *v = r.f32()?;
            }
        }
        let n = r.u16()? as usize;
        let mut weather = Vec::with_capacity(n);
        for _ in 0..n {
            weather.push((r.str()?, r.bytes()?));
        }
        let mult = Multipliers {
            stab: r.f32()?,
            pvp_bonus: r.f32()?,
            shadow_atk: r.f32()?,
            shadow_def: r.f32()?,
            weather: r.f32()?,
            friendship: [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?],
        };
        let n = r.u32()? as usize;
        let mut moves = Vec::with_capacity(n);
        for _ in 0..n {
            moves.push(Move {
                id: r.str()?,
                name: r.str()?,
                typ: r.u8()?,
                is_fast: r.u8()? != 0,
                pvp_power: r.u16()?,
                pvp_energy: r.u8()?,
                pvp_turns: r.u8()?,
                buff_chance: r.f32()?,
                buff_self: [r.u8()? as i8, r.u8()? as i8],
                buff_opp: [r.u8()? as i8, r.u8()? as i8],
                pve: match r.u8()? {
                    0 => None,
                    _ => Some(PveMove {
                        power: r.u16()?,
                        energy_delta: r.u16()? as i16,
                        duration_ms: r.u16()?,
                        window_start_ms: r.u16()?,
                        window_end_ms: r.u16()?,
                    }),
                },
            });
        }
        let n = r.u32()? as usize;
        let mut species = Vec::with_capacity(n);
        for _ in 0..n {
            species.push(Species {
                id: r.str()?,
                name: r.str()?,
                dex: r.u16()?,
                base: BaseStats { atk: r.u16()?, def: r.u16()?, sta: r.u16()? },
                types: [r.u8()?, r.u8()?],
                fast: r.u16s()?,
                charged: r.u16s()?,
                elite: r.u16s()?,
                tags: r.u32()?,
                family: r.str()?,
                parent: r.str()?,
                buddy_km: r.u8()?,
                third_move_cost: r.u32()?,
                released: r.u8()? != 0,
                avg_weight_kg: r.f32()?,
                avg_height_m: r.f32()?,
            });
        }
        Some(Self::new(source, stardust_cost, candy_cost, xl_candy_cost, chart, weather, mult, species, moves))
    }
}

/// The game data compiled into this binary (`assets/gamedata.bin`), if present.
pub fn embedded() -> Option<&'static GameData> {
    static BYTES: &[u8] = include_bytes!("../assets/gamedata.bin");
    static GD: OnceLock<Option<GameData>> = OnceLock::new();
    GD.get_or_init(|| GameData::from_bytes(BYTES)).as_ref()
}

#[derive(Debug)]
struct Indexes {
    species: HashMap<String, usize>,
    moves: HashMap<String, u16>,
}

/// "Raichu (Alolan)" → "Raichu": OCR only ever sees the species name.
/// Weight / height that this species can really have (XXS…XXL included; the same bounds the
/// species detection uses). A misread ("81" for 0.81 kg, "594.02" for 94.02) falls outside.
pub fn plausible_size(s: &Species, weight: Option<f32>, height: Option<f32>) -> (bool, bool) {
    let ok_w = weight.is_none_or(|w| s.avg_weight_kg <= 0.0 || (0.2..=4.0).contains(&(w / s.avg_weight_kg)));
    let ok_h = height.is_none_or(|h| s.avg_height_m <= 0.0 || (0.4..=2.2).contains(&(h / s.avg_height_m)));
    (ok_w, ok_h)
}

/// "Nidoran♀" / "Nidoran♂" on screen; the data says "Nidoran Female" / "Nidoran Male". OCR turns
/// ♀ into f, P, S, Q, 9… and ♂ into d, o, m…; anything else stays plain "nidoran" (both: the
/// size then tells them apart, a female is 7 kg / 0.4 m, a male 9 kg / 0.5 m).
pub fn nidoran(key: &str) -> String {
    let Some(rest) = key.strip_prefix("nidoran") else { return key.to_string() };
    match rest {
        "female" | "f" | "p" | "s" | "q" | "9" | "e" => "nidoranfemale".into(),
        "male" | "m" | "d" | "o" | "c" | "3" => "nidoranmale".into(),
        _ => "nidoran".into(),
    }
}

fn base_name(display: &str) -> &str {
    display.split(" (").next().unwrap_or(display)
}

pub fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes())
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u16(v.len() as u16);
        self.0.extend_from_slice(v);
    }
    fn str(&mut self, s: &str) {
        self.bytes(s.as_bytes())
    }
    fn u16s(&mut self, v: &[u16]) {
        self.u16(v.len() as u16);
        v.iter().for_each(|x| self.u16(*x));
    }
    fn u32s(&mut self, v: &[u32]) {
        self.u16(v.len() as u16);
        v.iter().for_each(|x| self.u32(*x));
    }
}

struct R<'a> {
    b: &'a [u8],
    p: usize,
}
impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.p..self.p + n)?;
        self.p += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u16()? as usize;
        Some(self.take(n)?.to_vec())
    }
    fn str(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?).ok()
    }
    fn u16s(&mut self) -> Option<Vec<u16>> {
        let n = self.u16()? as usize;
        (0..n).map(|_| self.u16()).collect()
    }
    fn u32s(&mut self) -> Option<Vec<u32>> {
        let n = self.u16()? as usize;
        (0..n).map(|_| self.u32()).collect()
    }
}
