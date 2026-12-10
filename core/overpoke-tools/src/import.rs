//! `overpoke-tools import <pvpoke gamemaster.json> <pokeminers latest.json> <out.bin>`

use std::collections::HashMap;

use overpoke_core::gamedata::{tag, GameData, Move, Multipliers, PveMove, Species};
use overpoke_core::ivcalc::BaseStats;
use overpoke_core::types::{self, Chart, NONE, TYPE_COUNT};
use serde_json::Value;

fn read(path: &str) -> Result<Value, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&s).map_err(|e| format!("{path}: {e}"))
}

fn u(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().map(|f| f as u64)).unwrap_or(0)
}

fn f(v: &Value, default: f32) -> f32 {
    v.as_f64().map(|x| x as f32).or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(default)
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn buff_pair(v: &Value) -> [i8; 2] {
    let a = v.as_array();
    let g = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_i64).unwrap_or(0) as i8;
    [g(0), g(1)]
}

/// `V0013_MOVE_WRAP` / `V0200_MOVE_FURY_CUTTER_FAST` → `WRAP` / `FURY_CUTTER`.
fn pm_move_key(template_id: &str) -> Option<String> {
    if !(template_id.starts_with('V') && template_id[1..].chars().take(4).all(|c| c.is_ascii_digit())) {
        return None;
    }
    let name = template_id.split_once("_MOVE_")?.1;
    Some(name.strip_suffix("_FAST").unwrap_or(name).to_string())
}

pub fn run(pvpoke_path: &str, pm_path: &str, out: &str) -> Result<(), String> {
    let pvp = read(pvpoke_path)?;
    let pm = read(pm_path)?;
    let pm: HashMap<String, Value> = pm
        .as_array()
        .ok_or("PokeMiners file: expected an array")?
        .iter()
        .filter_map(|e| Some((e["templateId"].as_str()?.to_string(), e["data"].clone())))
        .collect();

    // ---- PvE move stats
    let mut pve: HashMap<String, PveMove> = HashMap::new();
    for (tid, d) in &pm {
        let (Some(key), Some(ms)) = (pm_move_key(tid), d.get("moveSettings")) else { continue };
        pve.insert(
            key,
            PveMove {
                power: f(&ms["power"], 0.0).round() as u16,
                energy_delta: ms["energyDelta"].as_i64().unwrap_or(0) as i16,
                duration_ms: u(&ms["durationMs"]) as u16,
                window_start_ms: u(&ms["damageWindowStartMs"]) as u16,
                window_end_ms: u(&ms["damageWindowEndMs"]) as u16,
            },
        );
    }

    // ---- type chart
    let mut chart: Chart = [[1.0; TYPE_COUNT]; TYPE_COUNT];
    for d in pm.values() {
        let Some(te) = d.get("typeEffective") else { continue };
        let Some(row) = te["attackType"].as_str().and_then(types::by_name) else { continue };
        for (i, v) in te["attackScalar"].as_array().into_iter().flatten().enumerate().take(TYPE_COUNT) {
            chart[row as usize][i] = f(v, 1.0);
        }
    }

    // ---- weather
    let mut weather: Vec<(String, Vec<u8>)> = pm
        .values()
        .filter_map(|d| d.get("weatherAffinities"))
        .map(|w| {
            let types = strs(&w["pokemonType"]).iter().filter_map(|t| types::by_name(t)).collect();
            (w["weatherCondition"].as_str().unwrap_or("").to_string(), types)
        })
        .collect();
    weather.sort();

    // ---- settings
    let bs = &pm.get("BATTLE_SETTINGS").ok_or("missing BATTLE_SETTINGS")?["battleSettings"];
    let cs = &pm.get("COMBAT_SETTINGS").ok_or("missing COMBAT_SETTINGS")?["combatSettings"];
    let wb = pm.get("WEATHER_BONUS_SETTINGS").map(|d| d["weatherBonusSettings"].clone()).unwrap_or_default();
    let mut friendship = [1.0f32; 5];
    for (i, slot) in friendship.iter_mut().enumerate() {
        if let Some(d) = pm.get(&format!("FRIENDSHIP_LEVEL_{i}")) {
            *slot = f(&d["friendshipMilestoneSettings"]["attackBonusPercentage"], 1.0);
        }
    }
    let mult = Multipliers {
        stab: f(&bs["sameTypeAttackBonusMultiplier"], 1.2),
        pvp_bonus: f(&cs["fastAttackBonusMultiplier"], 1.3),
        shadow_atk: f(&bs["shadowPokemonAttackBonusMultiplier"], 1.2),
        shadow_def: f(&bs["shadowPokemonDefenseBonusMultiplier"], 0.833_333_3),
        weather: f(&wb["attackBonusMultiplier"], 1.2),
        friendship,
    };
    let up = &pm.get("POKEMON_UPGRADE_SETTINGS").ok_or("missing POKEMON_UPGRADE_SETTINGS")?["pokemonUpgrades"];
    let nums = |v: &Value| v.as_array().into_iter().flatten().map(u).collect::<Vec<_>>();
    let stardust_cost = nums(&up["stardustCost"]).into_iter().map(|x| x as u32).collect();
    let candy_cost = nums(&up["candyCost"]).into_iter().map(|x| x as u16).collect();
    let xl_candy_cost = nums(&up["xlCandyCost"]).into_iter().map(|x| x as u16).collect();

    // ---- moves (PvPoke defines the set; PvE stats joined by id)
    let mut moves = Vec::new();
    let mut missing_pve = Vec::new();
    for m in pvp["moves"].as_array().ok_or("PvPoke: no moves")? {
        let id = m["moveId"].as_str().unwrap_or_default().to_string();
        let energy = u(&m["energy"]);
        let is_fast = energy == 0;
        let target = m["buffTarget"].as_str().unwrap_or("");
        let (buff_self, buff_opp) = match target {
            "self" => (buff_pair(&m["buffs"]), [0, 0]),
            "opponent" => ([0, 0], buff_pair(&m["buffs"])),
            "both" => (buff_pair(&m["buffsSelf"]), buff_pair(&m["buffsOpponent"])),
            _ => ([0, 0], [0, 0]),
        };
        // Hidden Power has one PvE entry for all types; techno/weather variants likewise.
        let p = pve.get(&id).copied().or_else(|| {
            ["HIDDEN_POWER", "TECHNO_BLAST", "GULP_MISSILE"]
                .iter()
                .find(|base| id.starts_with(*base))
                .and_then(|base| pve.get(*base).copied())
        });
        if p.is_none() {
            missing_pve.push(id.clone());
        }
        moves.push(Move {
            name: m["name"].as_str().unwrap_or(&id).to_string(),
            typ: m["type"].as_str().and_then(types::by_name).unwrap_or(0),
            is_fast,
            pvp_power: u(&m["power"]) as u16,
            pvp_energy: if is_fast { u(&m["energyGain"]) } else { energy } as u8,
            pvp_turns: u(&m["turns"]).max(1) as u8,
            buff_chance: if target.is_empty() { 0.0 } else { f(&m["buffApplyChance"], 1.0) },
            buff_self,
            buff_opp,
            pve: p,
            id,
        });
    }
    let move_idx: HashMap<String, u16> = moves.iter().enumerate().map(|(i, m)| (m.id.clone(), i as u16)).collect();
    let ids = |v: &Value| strs(v).iter().filter_map(|s| move_idx.get(s).copied()).collect::<Vec<u16>>();

    // ---- average weight / height per form, keyed by "DEX:FORMNAME" and "DEX:" (default form)
    let mut size: HashMap<String, (f32, f32)> = HashMap::new();
    for (tid, d) in &pm {
        let Some(ps) = d.get("pokemonSettings") else { continue };
        let Some(rest) = tid.strip_prefix('V') else { continue };
        let Some((dex, name)) = rest.split_once("_POKEMON_") else { continue };
        let Ok(dex) = dex.parse::<u32>() else { continue };
        let v = (f(&ps["pokedexWeightKg"], 0.0), f(&ps["pokedexHeightM"], 0.0));
        size.insert(format!("{dex}:{name}"), v);
        if ps.get("form").is_none() {
            size.insert(format!("{dex}:"), v);
        }
    }
    let size_of = |dex: u64, id: &str| -> (f32, f32) {
        let up = id.to_uppercase();
        let variants = [up.clone(), up.replace("_ALOLAN", "_ALOLA"), up.replace("_GALARIAN", "_GALARIAN"), up.replace("_PALDEAN", "_PALDEA")];
        variants
            .iter()
            .find_map(|v| size.get(&format!("{dex}:{v}")))
            .or_else(|| size.get(&format!("{dex}:")))
            .copied()
            .unwrap_or((0.0, 0.0))
    };

    // ---- species
    let mut species = Vec::new();
    for p in pvp["pokemon"].as_array().ok_or("PvPoke: no pokemon")? {
        let t = strs(&p["types"]);
        let ty = |i: usize| t.get(i).and_then(|s| types::by_name(s)).unwrap_or(NONE);
        let mut elite = ids(&p["eliteMoves"]);
        elite.extend(ids(&p["legacyMoves"]));
        elite.sort();
        elite.dedup();
        let tags = strs(&p["tags"])
            .iter()
            .filter_map(|t| tag::NAMES.iter().find(|(n, _)| n == t).map(|(_, b)| *b))
            .fold(0, |a, b| a | b);
        let mut charged = ids(&p["chargedMoves"]);
        charged.extend(ids(&p["extraChargedMoves"]));
        let (avg_weight_kg, avg_height_m) = size_of(u(&p["dex"]), p["speciesId"].as_str().unwrap_or_default());
        species.push(Species {
            avg_weight_kg,
            avg_height_m,
            id: p["speciesId"].as_str().unwrap_or_default().to_string(),
            name: p["speciesName"].as_str().unwrap_or_default().to_string(),
            dex: u(&p["dex"]) as u16,
            base: BaseStats {
                atk: u(&p["baseStats"]["atk"]) as u16,
                def: u(&p["baseStats"]["def"]) as u16,
                sta: u(&p["baseStats"]["hp"]) as u16,
            },
            types: [ty(0), ty(1)],
            fast: ids(&p["fastMoves"]),
            charged,
            elite,
            tags,
            family: p["family"]["id"].as_str().unwrap_or_default().to_string(),
            parent: p["family"]["parent"].as_str().unwrap_or_default().to_string(),
            buddy_km: u(&p["buddyDistance"]) as u8,
            third_move_cost: u(&p["thirdMoveCost"]) as u32,
            released: p["released"].as_bool().unwrap_or(true),
        });
    }

    let source = format!(
        "PvPoke gamemaster ({}) + PokeMiners game master",
        pvp["timestamp"].as_str().or(pvp["id"].as_str()).unwrap_or("?")
    );
    let gd = GameData::new(source, stardust_cost, candy_cost, xl_candy_cost, chart, weather, mult, species, moves);
    let bytes = gd.to_bytes();
    GameData::from_bytes(&bytes).ok_or("roundtrip failed")?;
    std::fs::write(out, &bytes).map_err(|e| e.to_string())?;
    println!(
        "{} species, {} moves ({} without PvE stats: {}), {} weather → {} ({} KB)",
        gd.species.len(),
        gd.moves.len(),
        missing_pve.len(),
        missing_pve.iter().cloned().collect::<Vec<_>>().join(", "),
        gd.weather.len(),
        out,
        bytes.len() / 1024
    );
    Ok(())
}
