//! Game-data queries for the viewer UI. Each returns a JSON string; these are called on
//! user interaction only (never per frame), so JSON's convenience wins over speed here.

use overpoke_core::gamedata::{tag, GameData, Move, Species};
use overpoke_core::ivcalc::{self, Ivs, League, ScanInput, GREAT, MASTER, ULTRA};
use overpoke_core::types;
use serde_json::{json, Value};

fn gd() -> Option<&'static GameData> {
    overpoke_core::gamedata::embedded()
}

fn tag_names(t: u32) -> Vec<&'static str> {
    tag::NAMES.iter().filter(|(_, b)| t & b != 0).map(|(n, _)| *n).collect()
}

fn type_names(t: [u8; 2]) -> Vec<&'static str> {
    t.iter().filter(|x| **x != types::NONE).map(|x| types::name(*x)).collect()
}

fn move_json(m: &Move) -> Value {
    json!({
        "id": m.id, "name": m.name, "type": types::name(m.typ), "fast": m.is_fast,
        "pvp": { "power": m.pvp_power, "energy": m.pvp_energy, "turns": m.pvp_turns,
                 "buffChance": m.buff_chance, "buffSelf": m.buff_self, "buffOpp": m.buff_opp },
        "pve": m.pve.map(|p| json!({ "power": p.power, "energy": p.energy_delta, "durationMs": p.duration_ms })),
    })
}

const LEAGUES: [(&str, League); 3] = [("great", GREAT), ("ultra", ULTRA), ("master", MASTER)];

fn rank1(s: &Species, league: League) -> Option<Value> {
    let (iv, r) = ivcalc::pvp_best(s.base, league, 0)?;
    Some(json!({ "iv": [iv.atk, iv.def, iv.sta], "level": ivcalc::level_of(r.level_idx), "cp": r.cp }))
}

pub fn species_index() -> String {
    let Some(g) = gd() else { return "[]".into() };
    let rows: Vec<Value> = g
        .species
        .iter()
        .map(|s| json!([s.id, s.name, s.dex, type_names(s.types), s.base.atk, s.base.def, s.base.sta, tag_names(s.tags), s.released]))
        .collect();
    Value::Array(rows).to_string()
}

pub fn species_detail(id: &str) -> String {
    let Some(g) = gd() else { return "null".into() };
    let Some(s) = g.species(id) else { return "null".into() };
    let weak: Vec<Value> = (0..types::TYPE_COUNT as u8)
        .map(|t| json!({ "type": types::name(t), "mult": types::effectiveness(&g.chart, t, s.types) }))
        .collect();
    let hundo = Ivs { atk: 15, def: 15, sta: 15 };
    let max_cp = json!({
        "l20": ivcalc::cp(s.base, hundo, ivcalc::idx_of(20.0)),
        "l25": ivcalc::cp(s.base, hundo, ivcalc::idx_of(25.0)),
        "l40": ivcalc::cp(s.base, hundo, ivcalc::idx_of(40.0)),
        "l50": ivcalc::cp(s.base, hundo, ivcalc::idx_of(50.0)),
        "l51": ivcalc::cp(s.base, hundo, ivcalc::idx_of(51.0)),
    });
    let evolutions: Vec<&str> = g.species.iter().filter(|x| x.parent == s.id).map(|x| x.id.as_str()).collect();
    let leagues: Value = LEAGUES.iter().map(|(n, l)| (n.to_string(), rank1(s, *l).unwrap_or(Value::Null))).collect::<serde_json::Map<_, _>>().into();
    json!({
        "id": s.id, "name": s.name, "dex": s.dex, "types": type_names(s.types),
        "base": { "atk": s.base.atk, "def": s.base.def, "sta": s.base.sta },
        "tags": tag_names(s.tags), "family": s.family, "parent": s.parent, "evolutions": evolutions,
        "buddyKm": s.buddy_km, "thirdMoveCost": s.third_move_cost, "released": s.released,
        "fast": s.fast.iter().map(|i| move_json(g.move_at(*i))).collect::<Vec<_>>(),
        "charged": s.charged.iter().map(|i| move_json(g.move_at(*i))).collect::<Vec<_>>(),
        "elite": s.elite.iter().map(|i| g.move_at(*i).id.clone()).collect::<Vec<_>>(),
        "defense": weak, "maxCp": max_cp, "rank1": leagues,
    })
    .to_string()
}

/// IV solver for the manual calculator (and later the OCR pipeline).
/// `stardust` 0 = unknown; `kind`: 0 normal, 1 lucky, 2 shadow, 3 purified.
pub fn iv_solve(id: &str, cp: u32, hp: u32, stardust: u32, iv_floor: u8, kind: u8) -> String {
    let Some(g) = gd() else { return "null".into() };
    let Some(s) = g.species(id) else { return "null".into() };
    let factor = match kind {
        1 => 0.5,
        2 => 1.2,
        3 => 0.9,
        _ => 1.0,
    };
    let level_range = if stardust > 0 {
        let l = g.levels_for_stardust(stardust, factor);
        l.first().zip(l.last()).map(|(a, b)| (*a, *b))
    } else {
        None
    };
    let floor = if kind == 1 { iv_floor.max(12) } else { iv_floor };
    let input = ScanInput { cp, hp: (hp > 0).then_some(hp), level_range, iv_floor: floor, ..Default::default() };
    let mut c = ivcalc::solve(s.base, &input);
    c.sort_by(|a, b| b.iv.percent().total_cmp(&a.iv.percent()));
    let total = c.len();
    let rows: Vec<Value> = c
        .iter()
        .take(60)
        .map(|x| {
            let ranks: serde_json::Map<String, Value> = LEAGUES
                .iter()
                .map(|(n, l)| {
                    let r = ivcalc::pvp_rank(s.base, x.iv, *l, floor);
                    (n.to_string(), r.map(|r| json!({ "rank": r.rank, "cp": r.cp, "level": ivcalc::level_of(r.level_idx), "percent": r.percent })).unwrap_or(Value::Null))
                })
                .collect();
            json!({ "level": ivcalc::level_of(x.level_idx), "iv": [x.iv.atk, x.iv.def, x.iv.sta], "percent": x.iv.percent(), "pvp": ranks })
        })
        .collect();
    json!({ "total": total, "candidates": rows }).to_string()
}

pub fn type_chart() -> String {
    let Some(g) = gd() else { return "null".into() };
    json!({ "types": types::NAMES, "chart": g.chart.iter().map(|r| r.to_vec()).collect::<Vec<_>>(),
            "weather": g.weather.iter().map(|(w, t)| json!({ "weather": w, "types": t.iter().map(|x| types::name(*x)).collect::<Vec<_>>() })).collect::<Vec<_>>() })
    .to_string()
}

pub fn data_source() -> String {
    gd().map(|g| g.source.clone()).unwrap_or_else(|| "no game data".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_and_solver_produce_json() {
        let d: Value = serde_json::from_str(&species_detail("medicham")).unwrap();
        assert_eq!(d["dex"], 308);
        assert!(d["fast"].as_array().unwrap().len() >= 2);
        assert!(d["rank1"]["great"]["cp"].as_u64().unwrap() <= 1500);
        let r: Value = serde_json::from_str(&iv_solve("doduo", 527, 65, 1900, 4, 0)).unwrap();
        assert!(r["total"].as_u64().unwrap() >= 1);
        let idx: Value = serde_json::from_str(&species_index()).unwrap();
        assert!(idx.as_array().unwrap().len() > 1000);
        println!("{}", &species_detail("medicham")[..400]);
    }
}

/// Read a Pokémon detail page from OCR lines (`l t r b<TAB>text`). Returns JSON or "null".
pub fn scan_detail(ocr: &str) -> String {
    scan_screen(ocr, None, "")
}

/// Pixels of the frame the OCR came from, for reading appraisal bars.
pub struct Pixels<'a> {
    pub buf: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub pixel_stride: usize,
}

/// Detail page, optionally with the appraisal panel open (then IVs are exact).
/// `prefer`: species id of the Pokémon whose page was open moments ago ("" = none).
pub fn scan_screen(ocr: &str, px: Option<Pixels>, prefer: &str) -> String {
    use overpoke_core::{appraisal, detail, vivillon};
    let Some(g) = gd() else { return "null".into() };
    let lines = detail::parse_lines(ocr);
    let caught = appraisal::read_caught(&lines);
    let bars = px.as_ref().and_then(|p| appraisal::read_bars(p.buf, p.width, p.height, p.stride, p.pixel_stride, &lines));
    let favorite = px.as_ref().and_then(|p| appraisal::read_favorite(p.buf, p.width, p.height, p.stride, p.pixel_stride, &lines));
    let pattern_fp = px.as_ref().and_then(|p| vivillon::fingerprint(p.buf, p.width, p.height, p.stride, p.pixel_stride, &lines));
    let hint = caught.as_ref().map(|c| c.species.as_str());
    let prefer = Some(prefer).filter(|p| !p.is_empty());
    let by_bars = bars.and_then(|b| detail::resolve_prefer(g, &lines, Some(b), hint, prefer));
    let bars_rejected = bars.is_some() && by_bars.is_none();
    let bars = bars.filter(|_| !bars_rejected);
    // An OverPoke nickname carries the ID and exact IVs (verified by its check character).
    let page_name = detail::read_page(&lines).name;
    let strict = page_name.as_deref().and_then(overpoke_core::naming::parse);
    // A name whose purpose the user changed by hand: the app confirms it against the saved IVs.
    let edited = if strict.is_none() { page_name.as_deref().and_then(overpoke_core::naming::parse_edited) } else { None };
    // The appraisal bars show other IVs than the name carries: the name was pasted onto the
    // wrong Pokémon (the clipboard still held the previous one's). Its ID isn't this one's.
    let bars_disagree = |iv: overpoke_core::ivcalc::Ivs| bars.is_some_and(|b| b != [iv.atk, iv.def, iv.sta]);
    let strict = strict.filter(|n| !bars_disagree(n.iv));
    let edited = edited.filter(|n| !bars_disagree(n.iv));
    let named = strict.or(edited);
    // Only a strictly valid name may supply IVs; an edited one is confirmed by the app first.
    let name_ivs = strict.map(|n| [n.iv.atk, n.iv.def, n.iv.sta]);
    // Exact IVs should always fit CP/HP; if OCR/pixels disagree, fall back to none.
    let first = by_bars.or_else(|| detail::resolve_prefer(g, &lines, Some(name_ivs?), hint, prefer));
    // The IVs of a verified OverPoke name don't fit what was read: something on the page was
    // misread (CP, HP, stardust). Whatever is solved without them is never "exact".
    let name_ivs_rejected = first.is_none() && bars.is_none() && strict.is_some();
    let s = first.or_else(|| detail::resolve_prefer(g, &lines, None, hint, prefer));
    let Some(s) = s else { return "null".into() };
    let p = &s.page;
    let nickname = p.name.clone().filter(|n| is_real_nickname(n, &s.species.name));
    let mut c = s.candidates.clone();
    c.sort_by(|a, b| b.iv.percent().total_cmp(&a.iv.percent()));
    let best = c.first().copied();
    let pvp = best.map(|b| {
        let m: serde_json::Map<String, Value> = LEAGUES
            .iter()
            .map(|(n, l)| {
                let r = ivcalc::pvp_rank(s.species.base, b.iv, *l, if p.lucky { 12 } else { 0 });
                (n.to_string(), r.map(|r| json!({ "rank": r.rank, "cp": r.cp, "percent": r.percent })).unwrap_or(Value::Null))
            })
            .collect();
        Value::Object(m)
    });
    let pct: Vec<f32> = c.iter().map(|x| x.iv.percent()).collect();
    // A weight/height this species can't have is a misread: report it as unreadable, so it never
    // becomes a fingerprint that makes the same Pokémon look new.
    let (w_ok, h_ok) = overpoke_core::gamedata::plausible_size(
        s.species,
        p.weight.as_deref().and_then(|v| v.parse().ok()),
        p.height.as_deref().and_then(|v| v.parse().ok()),
    );
    let weight_ok = p.weight.clone().filter(|_| w_ok);
    let height_ok = p.height.clone().filter(|_| h_ok);
    // All of the species' types visible (not "ELECTRIC / PSY…" half hidden by the professor).
    let types_read = {
        let mut seen = p.types.clone();
        let mut want: Vec<u8> = s.species.types.iter().copied().filter(|t| *t != overpoke_core::types::NONE).collect();
        seen.sort();
        want.sort();
        !seen.is_empty() && seen == want
    };
    json!({
        "speciesId": s.species.id, "speciesName": s.species.name, "dex": s.species.dex,
        "nickname": nickname, "cp": p.cp, "hp": p.hp, "hpMax": p.hp_max,
        "weight": weight_ok, "height": height_ok, "lucky": p.lucky, "shadow": s.shadow, "purified": s.purified,
        "typesRead": types_read,
        // Legendary / mythical species (Pokédex data): kept as collection when nothing else applies.
        "legendary": s.species.has(overpoke_core::gamedata::tag::LEGENDARY) || s.species.has(overpoke_core::gamedata::tag::MYTHICAL),
        "tags": p.tags, "tagsRead": p.tags_read, "favorite": favorite, "moves": s.moves, "stardustCost": p.stardust_cost,
        // Scatterbug / Spewpa: the Vivillon pattern icon's colours, and the pattern the user's own
        // nickname names ("Modern"), from which OverPoke learns what each icon looks like.
        "patternFp": pattern_fp.filter(|_| vivillon::shows_pattern(&s.species.id)).map(|f| f.to_vec()),
        "patternNamed": nickname.as_deref().filter(|_| vivillon::shows_pattern(&s.species.id)).and_then(vivillon::pattern_by_name),
        "candidates": c.len(),
        "nameIvsRejected": name_ivs_rejected,
        "fittingIvs": name_ivs_rejected.then(|| c.iter().map(|x| [x.iv.atk, x.iv.def, x.iv.sta]).collect::<std::collections::HashSet<_>>()),
        "barsRejected": bars_rejected,
        "ivs": c.iter().take(10).map(|x| json!({ "level": ivcalc::level_of(x.level_idx), "iv": [x.iv.atk, x.iv.def, x.iv.sta], "percent": x.iv.percent() })).collect::<Vec<_>>(),
        "minPercent": pct.iter().copied().fold(f32::MAX, f32::min),
        "maxPercent": pct.iter().copied().fold(f32::MIN, f32::max),
        "pvp": pvp,
        "appraisal": bars.map(|b| json!(b)),
        "caughtDate": caught.as_ref().map(|c| c.date.clone()).or_else(|| p.caught_date.clone()),
        "caughtPlace": caught.as_ref().and_then(|c| c.place.clone()).or_else(|| p.caught_place.clone()),
        "caughtHow": p.caught_how,
        "oid": named.map(|n| n.oid),
        "namedPurpose": named.map(|n| n.purpose.letter().to_string()),
        "purposeEdited": edited.is_some(),
        "namedIv": named.map(|n| [n.iv.atk, n.iv.def, n.iv.sta]),
    })
    .to_string()
}

/// True if `name` is NOT just the species name (i.e. it's a real nickname).
fn is_real_nickname(name: &str, species_display: &str) -> bool {
    let base = species_display.split(" (").next().unwrap_or(species_display);
    overpoke_core::gamedata::normalize(name) != overpoke_core::gamedata::normalize(base)
}

#[cfg(test)]
mod scan_tests {
    #[test]
    fn scan_detail_json() {
        let ocr = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../overpoke-core/tests/fixtures/detail_203351.txt")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&super::scan_detail(&ocr)).unwrap();
        assert_eq!(v["speciesId"], "machamp");
        assert_eq!(v["lucky"], true);
        assert!(v["nickname"].is_string());
        assert!(v["candidates"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn wrong_name_is_told_from_the_page() {
        let ocr = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../overpoke-core/tests/fixtures/detail_scatterbug_wrong_name.txt")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&super::scan_detail(&ocr)).unwrap();
        assert_eq!(v["cp"], 205);
        assert_eq!(v["nameIvsRejected"], true);
        let fitting = v["fittingIvs"].as_array().unwrap();
        assert!(fitting.contains(&serde_json::json!([15, 13, 12])));
        assert!(!fitting.contains(&serde_json::json!([15, 13, 10])));
    }
}


/// Tracker facts for a classified screen, as a JSON array of `{ "kind": …, … }` objects.
pub fn scan_facts(label: &str, ocr: &str) -> String {
    use overpoke_core::screens::{self, Fact};
    let lines = overpoke_core::detail::parse_lines(ocr);
    let facts: Vec<Value> = screens::read(label, &lines)
        .into_iter()
        .map(|f| match f {
            Fact::Counter { key, value, max } => json!({ "kind": "counter", "key": key, "value": value, "max": max }),
            Fact::TagCount { tag, count } => json!({ "kind": "tag", "tag": tag, "count": count }),
            Fact::Friend { name, nickname, status, gift_waiting } => {
                json!({ "kind": "friend", "name": name, "nickname": nickname, "status": status, "giftWaiting": gift_waiting })
            }
            Fact::FriendProfile { name, nickname, level, xp, gift_sent } => {
                json!({ "kind": "friendProfile", "name": name, "nickname": nickname, "level": level, "xp": xp, "giftSent": gift_sent })
            }
            Fact::GiftOpened { sender, stop, place } => json!({ "kind": "giftOpened", "sender": sender, "stop": stop, "place": place }),
            Fact::Item { name, count } => json!({ "kind": "item", "name": name, "count": count }),
            Fact::Egg { walked, km } => json!({ "kind": "egg", "walked": walked, "km": km }),
            Fact::EggDetail { walked, km, received_place, received_date } => {
                json!({ "kind": "eggDetail", "walked": walked, "km": km, "place": received_place, "date": received_date })
            }
            Fact::TrainerStat { key, value } => json!({ "kind": "stat", "key": key, "value": value }),
            Fact::GridCard { cp, name } => {
                // Resolve the species when the card shows a species name (not a nickname).
                let sp = overpoke_core::gamedata::embedded().and_then(|g| {
                    g.species_by_name(&name).into_iter().find(|s| {
                        !s.has(overpoke_core::gamedata::tag::SHADOW) && !s.has(overpoke_core::gamedata::tag::MEGA)
                    })
                });
                let named = overpoke_core::naming::parse(&name);
                // Purpose letters changed by hand (PP… → XX…): the app confirms it by ID and IVs.
                let edited = overpoke_core::naming::parse_edited(&name);
                json!({
                    "kind": "gridCard", "cp": cp, "name": name, "speciesId": sp.map(|s| s.id.clone()),
                    "oid": named.map(|n| n.oid), "iv": named.map(|n| [n.iv.atk, n.iv.def, n.iv.sta]),
                    "edited": edited.map(|n| json!({ "oid": n.oid, "iv": [n.iv.atk, n.iv.def, n.iv.sta] })),
                })
            }
            Fact::Weather { condition, boosted } => json!({ "kind": "weather", "condition": condition, "boosted": boosted }),
            Fact::StorageSearch { query, results } => json!({ "kind": "search", "query": query, "results": results }),
            Fact::TagList { tags, sheet, end } => json!({ "kind": "tagList", "tags": tags, "sheet": sheet, "end": end }),
            Fact::TagDeleteConfirm { tag } => json!({ "kind": "tagDelete", "tag": tag }),
            Fact::GymBadge { name, victories, time_defended, treats, defending } => json!({
                "kind": "gymBadge", "name": name, "victories": victories, "timeDefended": time_defended,
                "treats": treats, "defending": defending,
            }),
            Fact::TransferConfirm { count, name } => json!({ "kind": "transferConfirm", "count": count, "name": name }),
            Fact::SelectMode { selected } => json!({ "kind": "selectMode", "selected": selected }),
            Fact::GymDefenders { defenders, complete } => json!({
                "kind": "gymDefenders", "complete": complete,
                "defenders": defenders.into_iter().map(|(n, t)| json!({ "name": n, "time": t })).collect::<Vec<_>>(),
            }),
            Fact::Medal { name, progress, goal } => json!({ "kind": "medal", "name": name, "progress": progress, "goal": goal }),
            Fact::GymName { name, truncated } => json!({ "kind": "gymName", "name": name, "truncated": truncated }),
            Fact::BattleParty { league, name, members } => json!({
                "kind": "battleParty", "league": league, "name": name,
                "members": members.into_iter().map(|(cp, n)| {
                    let named = n.as_deref().and_then(overpoke_core::naming::parse);
                    json!({ "cp": cp, "name": n, "oid": named.map(|p| p.oid) })
                }).collect::<Vec<_>>(),
            }),
            Fact::BuddyHistory { species, days, last_together, caught_date, caught_place, activities } => {
                let sp = overpoke_core::gamedata::embedded().and_then(|g| {
                    g.species_by_name(&species).into_iter().find(|s| !s.has(overpoke_core::gamedata::tag::SHADOW) && !s.has(overpoke_core::gamedata::tag::MEGA))
                });
                json!({
                    "kind": "buddy", "species": species, "speciesId": sp.map(|s| s.id.clone()), "speciesName": sp.map(|s| s.name.clone()),
                    "days": days, "lastTogether": last_together, "caughtDate": caught_date, "caughtPlace": caught_place,
                    "activities": activities.into_iter().map(|(k, v)| (k, Value::String(v))).collect::<serde_json::Map<String, Value>>(),
                })
            }
        })
        .collect();
    Value::Array(facts).to_string()
}

/// IV estimate on the encounter screen. `source`: "wild" | "shadow" | "raid" | "research".
/// `boosted_types`: comma-separated types boosted by the current weather ("" = unknown).
pub fn scan_encounter(ocr: &str, source: &str, boosted_types: &str) -> String {
    use overpoke_core::encounter::{self, Source};
    let Some(g) = gd() else { return "null".into() };
    let lines = overpoke_core::detail::parse_lines(ocr);
    let Some((name, cp)) = encounter::read_pill(&lines) else { return "null".into() };
    let src = match source {
        "shadow" => Source::Shadow,
        "raid" => Source::Raid,
        "research" => Source::Research,
        _ => Source::Wild,
    };
    // Weather boost: known if we've seen the weather screen recently and know the species' types.
    let boosted = (!boosted_types.is_empty()).then(|| {
        let bt: Vec<&str> = boosted_types.split(',').collect();
        g.species_by_name(&name).first().is_some_and(|s| s.types.iter().any(|t| *t != types::NONE && bt.contains(&types::name(*t))))
    });
    let Some(e) = encounter::estimate(g, &name, cp, src, boosted) else { return "null".into() };
    let pct: Vec<f32> = e.candidates.iter().map(|c| c.iv.percent()).collect();
    let lv: Vec<f32> = e.candidates.iter().map(|c| ivcalc::level_of(c.level_idx)).collect();
    json!({
        "speciesId": e.species.id, "speciesName": e.species.name, "cp": e.cp, "source": src.name(),
        "boosted": boosted, "candidates": e.candidates.len(),
        "minPercent": pct.iter().copied().fold(f32::MAX, f32::min), "maxPercent": pct.iter().copied().fold(f32::MIN, f32::max),
        "minLevel": lv.iter().copied().fold(f32::MAX, f32::min), "maxLevel": lv.iter().copied().fold(f32::MIN, f32::max),
        "hundoPossible": e.candidates.iter().any(|c| c.iv.atk == 15 && c.iv.def == 15 && c.iv.sta == 15),
    })
    .to_string()
}

/// Nickname suggestion. `purpose`: a purpose letter, or "" for automatic.
#[allow(clippy::too_many_arguments)]
pub fn suggest_name(
    atk: u8, def: u8, sta: u8, great: i32, ultra: i32, flags: u32, oid: u16, purpose: &str, rules: overpoke_core::naming::Rules,
) -> String {
    use overpoke_core::naming::{self, NameInput, Purpose};
    let input = NameInput {
        iv: Ivs { atk, def, sta },
        great_rank: (great > 0).then_some(great as u16),
        ultra_rank: (ultra > 0).then_some(ultra as u16),
        flags,
        oid,
    };
    let p = purpose.chars().next().and_then(Purpose::from_letter).unwrap_or_else(|| naming::auto_purpose_with(&input, &rules));
    json!({ "name": naming::build(p, &input), "purpose": p.letter().to_string(), "purposeName": p.name() }).to_string()
}

/// Best raid counters from the user's Pokémon. `tier`: 1, 3, 5, 6 = mega, 7 = legendary mega.
/// `owned`: JSON array of {id, species, cp, iv: [a,d,s] | null, level | null, fast | null, charged: [..], shadow}.
/// Suggested battle team for a league from the user's own Pokémon (exact IVs only): ranked by the
/// stat product each one reaches at the league's CP cap (level 50 at most), one per evolution
/// family, preferring Pokémon that share no type with those already picked. One that is already
/// above the cap can't take part. `ready`: only what's usable now (Great/Ultra: within 10% of the
/// cap; Master: ranked by current CP, no power-ups assumed). Pre-battle planning only, like any
/// team-building site.
pub fn league_team(league: &str, owned: &str, n: usize, ready: bool) -> String {
    let Some(g) = gd() else { return "[]".into() };
    let lg = match league {
        "great" => ivcalc::GREAT,
        "ultra" => ivcalc::ULTRA,
        _ => ivcalc::MASTER,
    };
    let list: Vec<Value> = serde_json::from_str(owned).unwrap_or_default();
    struct E<'a> { id: i64, s: &'a overpoke_core::gamedata::Species, cp: u32, r: ivcalc::PvpResult }
    let mut all: Vec<E> = list
        .iter()
        .filter_map(|o| {
            let a = o["iv"].as_array().filter(|a| a.len() == 3)?;
            let iv = Ivs { atk: a[0].as_u64()? as u8, def: a[1].as_u64()? as u8, sta: a[2].as_u64()? as u8 };
            let s = g.species(o["species"].as_str()?)?;
            let cp = o["cp"].as_u64()? as u32;
            if cp > lg.cp_cap || s.has(overpoke_core::gamedata::tag::MEGA) {
                return None;
            }
            if ready && lg.cp_cap != u32::MAX && (cp as f32) < lg.cp_cap as f32 * 0.9 {
                return None;
            }
            let r = ivcalc::pvp_rank(s.base, iv, lg, 0)?;
            Some(E { id: o["id"].as_i64()?, s, cp, r })
        })
        .collect();
    if ready && lg.cp_cap == u32::MAX {
        all.sort_by(|a, b| b.cp.cmp(&a.cp));
    } else {
        all.sort_by(|a, b| b.r.stat_product.total_cmp(&a.r.stat_product));
    }
    let mut picks: Vec<&E> = Vec::new();
    let family = |s: &overpoke_core::gamedata::Species| if s.family.is_empty() { s.id.clone() } else { s.family.clone() };
    for strict in [true, false] {
        for e in &all {
            if picks.len() >= n {
                break;
            }
            if picks.iter().any(|p| p.id == e.id || family(p.s) == family(e.s)) {
                continue;
            }
            let shares = picks.iter().any(|p| p.s.types.iter().any(|t| *t != types::NONE && e.s.types.contains(t)));
            if strict && shares {
                continue;
            }
            picks.push(e);
        }
    }
    Value::Array(
        picks
            .iter()
            .map(|e| json!({
                "id": e.id, "speciesId": e.s.id, "speciesName": e.s.name, "cp": e.cp, "targetCp": e.r.cp,
                "level": ivcalc::level_of(e.r.level_idx), "rank": e.r.rank, "percent": e.r.percent,
                "types": e.s.types.iter().filter(|t| **t != types::NONE).map(|t| types::name(*t)).collect::<Vec<_>>(),
            }))
            .collect(),
    )
    .to_string()
}

/// `owned` JSON (see `raid_counters`) as the raid model's input.
fn owned_list(owned: &str) -> Vec<overpoke_core::raid::Owned> {
    let list: Vec<Value> = serde_json::from_str(owned).unwrap_or_default();
    list.iter()
        .filter_map(|o| {
            let iv = o["iv"].as_array().filter(|a| a.len() == 3).map(|a| Ivs {
                atk: a[0].as_u64().unwrap_or(0) as u8,
                def: a[1].as_u64().unwrap_or(0) as u8,
                sta: a[2].as_u64().unwrap_or(0) as u8,
            });
            Some(overpoke_core::raid::Owned {
                id: o["id"].as_i64()?,
                species_id: o["species"].as_str()?.to_string(),
                cp: o["cp"].as_u64()? as u32,
                iv,
                level_idx: o["level"].as_f64().map(|l| ivcalc::idx_of(l as f32)),
                fast: o["fast"].as_str().map(String::from),
                charged: o["charged"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                shadow: o["shadow"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// Picks as JSON; "share" is the part of the foe's HP each one deals before fainting.
fn picks_json(picks: &[overpoke_core::raid::Pick], foe_hp: u32) -> Value {
    Value::Array(
        picks
            .iter()
            .map(|p| {
                json!({
                    "id": p.id, "speciesId": p.species.id, "speciesName": p.species.name, "cp": p.cp,
                    "dps": p.dps, "tdo": p.tdo, "seconds": p.seconds, "share": p.tdo / foe_hp.max(1) as f64,
                    "fast": p.fast.name, "charged": p.charged.name,
                    "fastType": types::name(p.fast.typ), "chargedType": types::name(p.charged.typ),
                    "assumedMoves": p.assumed_moves, "assumedStats": p.assumed_stats,
                })
            })
            .collect(),
    )
}

pub fn raid_counters(boss_id: &str, tier: i32, weather_types: &str, owned: &str, n: usize) -> String {
    let Some(g) = gd() else { return "[]".into() };
    let Some(boss) = g.species(boss_id) else { return "[]".into() };
    let tier = raid_tier(tier);
    let weather: Vec<u8> = weather_types.split(',').filter_map(types::by_name).collect();
    let picks = overpoke_core::raid::best_counters(g, boss, tier, &owned_list(owned), &weather, n);
    picks_json(&picks, tier.hp()).to_string()
}

/// A gym screen read from OCR: `{"kind": "lobby", "defenders": [cp…]}`,
/// `{"kind": "defender", "name", "cp"}` (VS / NEXT UP), `{"kind": "battle", "name", "cp",
/// "myName", "myCp", "timer"}`, `{"kind": "won"}`, or "null".
pub fn gym_screen(ocr: &str) -> String {
    use overpoke_core::gym::{self, GymScreen};
    match gym::read(&overpoke_core::detail::parse_lines(ocr)) {
        None => "null".into(),
        Some(GymScreen::Lobby { defenders }) => json!({ "kind": "lobby", "defenders": defenders }).to_string(),
        Some(GymScreen::Defender { name, cp }) => json!({ "kind": "defender", "name": name, "cp": cp }).to_string(),
        Some(GymScreen::Battle { my_name, my_cp, timer, name, cp }) => {
            json!({ "kind": "battle", "name": name, "cp": cp, "myName": my_name, "myCp": my_cp, "timer": timer }).to_string()
        }
        Some(GymScreen::Won) => json!({ "kind": "won" }).to_string(),
    }
}

/// Best attackers from `owned` against a gym defender shown as `name` with `cp` (raid damage
/// model: gyms have no shields). `{"enemy": id, "enemyName", "picks": [same as raid_counters]}`
/// or "null" when the species isn't recognised.
pub fn gym_counters(name: &str, cp: u32, weather_types: &str, owned: &str, n: usize) -> String {
    use overpoke_core::raid::{best_counters_vs, Foe};
    let Some(g) = gd() else { return "null".into() };
    let Some(s) = overpoke_core::battle::opponent_species(g, name, false) else { return "null".into() };
    let foe = Foe::defender(s, cp);
    let weather: Vec<u8> = weather_types.split(',').filter_map(types::by_name).collect();
    let picks = best_counters_vs(g, foe, &owned_list(owned), &weather, n);
    json!({ "enemy": s.id, "enemyName": s.name, "picks": picks_json(&picks, foe.hp) }).to_string()
}

/// The raid boss on a raid screen or lobby: `{"speciesId", "speciesName", "cp", "tier",
/// "tierFromCp"}` (tier as `raid_counters` takes it) or "null".
pub fn raid_boss(ocr: &str) -> String {
    let Some(g) = gd() else { return "null".into() };
    match overpoke_core::raid_screen::read(g, &overpoke_core::detail::parse_lines(ocr)) {
        None => "null".into(),
        Some(b) => json!({
            "speciesId": b.species.id, "speciesName": b.species.name, "cp": b.cp,
            "tier": overpoke_core::raid_screen::tier_number(b.tier), "tierFromCp": b.tier_from_cp,
        })
        .to_string(),
    }
}

fn raid_tier(tier: i32) -> overpoke_core::damage::RaidTier {
    use overpoke_core::damage::RaidTier;
    match tier {
        1 => RaidTier::One,
        3 => RaidTier::Three,
        6 => RaidTier::Mega,
        7 => RaidTier::MegaLegendary,
        _ => RaidTier::Five,
    }
}

/// Expected result of fighting a raid boss with these parties, used in order and then again
/// after reviving. `parties`: `[[{"tdo": n, "seconds": n}, …], …]`.
pub fn raid_outlook(tier: i32, parties: &str) -> String {
    let list: Vec<Vec<Value>> = serde_json::from_str(parties).unwrap_or_default();
    let parties: Vec<Vec<(f64, f64)>> = list
        .iter()
        .map(|p| p.iter().filter_map(|m| Some((m["tdo"].as_f64()?, m["seconds"].as_f64()?))).collect())
        .collect();
    let o = overpoke_core::raid::outlook(raid_tier(tier), &parties);
    json!({
        "bossHp": o.boss_hp, "timeLimit": o.time_limit,
        "runs": o.runs.iter().map(|(share, secs)| json!({ "share": share, "seconds": secs })).collect::<Vec<_>>(),
        "runsToWin": o.runs_to_win, "secondsToWin": o.seconds_to_win, "soloShare": o.solo_share,
        "runsInTime": o.runs_in_time, "trainers": o.trainers, "revives": o.revives,
    })
    .to_string()
}

/// How each of my Pokémon does 1-v-1 against each opponent.
/// `mine`: `[{id, species, cp, iv|null, shadow, fast|null, charged: []}]`, `enemies`: species ids.
/// Result: one entry per opponent, my Pokémon sorted best first.
pub fn matchups(league: &str, mine: &str, enemies: &str, shields: u8) -> String {
    use overpoke_core::matchup;
    let Some(g) = gd() else { return "[]".into() };
    let lg = match league {
        "great" => GREAT,
        "ultra" => ULTRA,
        _ => MASTER,
    };
    let list: Vec<Value> = serde_json::from_str(mine).unwrap_or_default();
    let fighters: Vec<(i64, matchup::Fighter)> = list
        .iter()
        .filter_map(|o| {
            let s = g.species(o["species"].as_str()?)?;
            let iv = o["iv"].as_array().filter(|a| a.len() == 3).map(|a| Ivs {
                atk: a[0].as_u64().unwrap_or(0) as u8,
                def: a[1].as_u64().unwrap_or(0) as u8,
                sta: a[2].as_u64().unwrap_or(0) as u8,
            });
            let charged: Vec<String> = o["charged"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let f = matchup::mine(g, s, o["cp"].as_u64()? as u32, iv, o["shadow"].as_bool().unwrap_or(false), o["fast"].as_str(), &charged)?;
            Some((o["id"].as_i64().unwrap_or(-1), f))
        })
        .collect();
    let ids: Vec<String> = serde_json::from_str(enemies).unwrap_or_default();
    let out: Vec<Value> = ids
        .iter()
        .filter_map(|id| {
            let s = g.species(id)?;
            let them = matchup::opponent(g, s, lg)?;
            let mut rows: Vec<(i64, &matchup::Fighter, matchup::Outcome)> =
                fighters.iter().map(|(i, f)| (*i, f, matchup::simulate(g, f, &them, shields))).collect();
            rows.sort_by(|a, b| b.2.rating.cmp(&a.2.rating));
            Some(json!({
                "enemy": s.id, "enemyName": s.name, "enemyCp": them.c.cp_now(),
                "enemyMoves": format!("{} / {}", them.fast.name, them.charged.name),
                "types": s.types.iter().filter(|t| **t != types::NONE).map(|t| types::name(*t)).collect::<Vec<_>>(),
                "mine": rows.iter().map(|(i, f, o)| json!({
                    "id": i, "speciesName": f.species.name, "rating": o.rating, "win": o.rating > 500,
                    "myHpLeft": o.my_hp_left, "theirHpLeft": o.their_hp_left,
                    "moves": format!("{} / {}", f.fast.name, f.charged.name), "assumedMoves": f.assumed_moves,
                })).collect::<Vec<_>>(),
            }))
        })
        .collect();
    Value::Array(out).to_string()
}

/// A battle screen: `{myName, myOid, myCp, bench, theirCp, theirName}` or "null".
pub fn battle_screen(ocr: &str) -> String {
    let lines = overpoke_core::detail::parse_lines(ocr);
    let Some(b) = overpoke_core::battle::read(&lines) else { return "null".into() };
    let oid = b.my_name.as_deref().and_then(overpoke_core::naming::parse).map(|p| p.oid);
    json!({ "myName": b.my_name, "myOid": oid, "myCp": b.my_cp, "bench": b.bench, "theirCp": b.their_cp, "theirName": b.their_name }).to_string()
}

/// The "CHOOSE YOUR PARTY" screen: `[{"cp", "name", "oid"}, …]` left to right, or "null".
pub fn battle_party(ocr: &str) -> String {
    let lines = overpoke_core::detail::parse_lines(ocr);
    let Some(p) = overpoke_core::battle::party(&lines) else { return "null".into() };
    Value::Array(
        p.into_iter()
            .map(|(cp, name)| {
                let oid = name.as_deref().and_then(overpoke_core::naming::parse).map(|x| x.oid);
                json!({ "cp": cp, "name": name, "oid": oid })
            })
            .collect(),
    )
    .to_string()
}

/// A Rocket grunt's "super effective against X-type Pokémon" hint: the type name, or "".
pub fn type_hint(ocr: &str) -> String {
    overpoke_core::battle::type_hint(&overpoke_core::detail::parse_lines(ocr)).map(|t| types::name(t).to_string()).unwrap_or_default()
}

/// Best attackers from `owned` against a stand-in Pokémon of type `typ` (see `raid::type_foe`):
/// `{"type", "picks": […]}` or "null".
pub fn type_counters(typ: &str, cp: u32, owned: &str, n: usize) -> String {
    let Some(g) = gd() else { return "null".into() };
    let Some(t) = types::by_name(typ) else { return "null".into() };
    let Some(foe) = overpoke_core::raid::type_foe(g, t, cp) else { return "null".into() };
    let picks = overpoke_core::raid::best_counters_vs(g, foe, &owned_list(owned), &[], n);
    json!({ "type": types::name(t), "picks": picks_json(&picks, foe.hp) }).to_string()
}

/// My battling Pokémon (same JSON as `matchups`) rated against the opponent on screen.
pub fn live_matchup(mine: &str, their_name: &str, their_cp: u32, rocket: bool, shields: u8) -> String {
    use overpoke_core::matchup;
    let Some(g) = gd() else { return "null".into() };
    let Some(s) = overpoke_core::battle::opponent_species(g, their_name, rocket) else { return "null".into() };
    let them = matchup::opponent_movesets(g, s, their_cp);
    if them.is_empty() {
        return "null".into();
    }
    let list: Vec<Value> = serde_json::from_str(mine).unwrap_or_default();
    let mut rows: Vec<Value> = list
        .iter()
        .filter_map(|o| {
            let sp = g.species(o["species"].as_str()?)?;
            let iv = o["iv"].as_array().filter(|a| a.len() == 3).map(|a| Ivs {
                atk: a[0].as_u64().unwrap_or(0) as u8,
                def: a[1].as_u64().unwrap_or(0) as u8,
                sta: a[2].as_u64().unwrap_or(0) as u8,
            });
            let charged: Vec<String> = o["charged"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let f = matchup::mine(g, sp, o["cp"].as_u64()? as u32, iv, o["shadow"].as_bool().unwrap_or(false), o["fast"].as_str(), &charged)?;
            let (worst, best) = matchup::simulate_range(g, &f, &them, shields)?;
            // "win": wins whatever moves they have; "lose": loses whatever they have; else it depends.
            let verdict = if worst.rating > 500 { "win" } else if best.rating < 500 { "lose" } else { "depends" };
            Some(json!({
                "id": o["id"], "speciesName": sp.name, "cp": o["cp"], "rating": worst.rating, "bestRating": best.rating,
                "verdict": verdict, "win": worst.rating > 500,
                "myHpLeft": worst.my_hp_left, "theirHpLeft": worst.their_hp_left,
                "bestMyHpLeft": best.my_hp_left, "bestTheirHpLeft": best.their_hp_left,
                "assumedMoves": f.assumed_moves,
            }))
        })
        .collect();
    // Safest first: the best worst case, then the best best case.
    rows.sort_by(|a, b| (b["rating"].as_u64(), b["bestRating"].as_u64()).cmp(&(a["rating"].as_u64(), a["bestRating"].as_u64())));
    json!({ "enemy": s.id, "enemyName": s.name, "movesets": them.len(), "mine": rows }).to_string()
}

/// Scrolled detail page checked against the remembered species: JSON or "null".
pub fn scan_scrolled(ocr: &str, species_id: &str) -> String {
    let Some(g) = gd() else { return "null".into() };
    let lines = overpoke_core::detail::parse_lines(ocr);
    let Some(s) = overpoke_core::detail::read_scrolled(g, &lines, species_id) else { return "null".into() };
    json!({
        "consistent": s.consistent, "oid": s.named.map(|n| n.oid), "moves": s.moves,
        "caughtHow": s.page.caught_how, "caughtPlace": s.page.caught_place, "caughtDate": s.page.caught_date,
        "weight": s.page.weight, "height": s.page.height,
    })
    .to_string()
}


/// Every OverPoke name visible anywhere on screen (any line, not just the name row):
/// JSON array of {oid, iv, purpose}. Used when the page can't be read in full.
pub fn find_names(ocr: &str) -> String {
    let lines = overpoke_core::detail::parse_lines(ocr);
    let mut seen = Vec::new();
    let out: Vec<Value> = lines
        .iter()
        .filter_map(|l| overpoke_core::naming::parse(&l.text))
        .filter(|p| {
            let new = !seen.contains(&p.oid);
            seen.push(p.oid);
            new
        })
        .map(|p| json!({ "oid": p.oid, "iv": [p.iv.atk, p.iv.def, p.iv.sta], "purpose": p.purpose.letter().to_string() }))
        .collect();
    Value::Array(out).to_string()
}

#[cfg(test)]
mod names_tests {
    #[test]
    fn finds_name_on_scrolled_page() {
        let ocr = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../overpoke-core/tests/fixtures/detail_scrolled_082930.txt")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&super::find_names(&ocr)).unwrap();
        assert_eq!(v[0]["oid"], 3);
        assert_eq!(v[0]["iv"], serde_json::json!([13, 13, 15]));
    }
}

/// What a partly visible detail page says about identity: species consistent with the visible
/// candy/types (all forms), plus weight/height if visible. JSON {species: [...], weight, height}.
pub fn identify_partial(ocr: &str) -> String {
    let Some(g) = gd() else { return "null".into() };
    let lines = overpoke_core::detail::parse_lines(ocr);
    let p = overpoke_core::detail::read_page(&lines);
    let Some(candy) = p.candy.as_deref() else { return json!({ "species": [], "weight": p.weight, "height": p.height }).to_string() };
    let family = format!("FAMILY_{}", candy.replace(['.', '\''], "").replace([' ', '-'], "_"));
    let mut sp: Vec<&overpoke_core::gamedata::Species> = g.species.iter().filter(|s| s.family == family).collect();
    if sp.is_empty() {
        sp = g.species_by_name(candy);
    }
    if !p.types.is_empty() {
        let mut want = p.types.clone();
        want.sort();
        sp.retain(|s| {
            let mut have: Vec<u8> = s.types.iter().copied().filter(|t| *t != types::NONE).collect();
            have.sort();
            have == want
        });
    }
    let ids: Vec<&str> = sp.iter().map(|s| s.id.as_str()).collect();
    json!({ "species": ids, "weight": p.weight, "height": p.height }).to_string()
}

#[cfg(test)]
mod partial_tests {
    #[test]
    fn identifies_scrolled_zangoose_by_candy_and_size() {
        let ocr = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../overpoke-core/tests/fixtures/detail_scrolled_zangoose.txt")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&super::identify_partial(&ocr)).unwrap();
        assert!(v["species"].as_array().unwrap().iter().any(|s| s == "zangoose"), "{v}");
        assert_eq!(v["weight"], "55.22");
        assert_eq!(v["height"], "1.44");
    }
}

/// Gym badge tier from the frame colour on a gym badge page: 0 none, 1 bronze, 2 silver, 3 gold;
/// -1 when it can't be told.
pub fn gym_tier(ocr: &str, px: Pixels) -> i32 {
    let lines = overpoke_core::detail::parse_lines(ocr);
    overpoke_core::badges::gym_tier(px.buf, px.width, px.height, px.stride, px.pixel_stride, &lines).map_or(-1, |t| t as i32)
}

/// What a page really is by its text ("" = leave it to the classifier). See `screens::content_label`.
pub fn content_label(ocr: &str) -> String {
    overpoke_core::screens::content_label(&overpoke_core::detail::parse_lines(ocr)).unwrap_or("").to_string()
}

/// Multi-select storage: `[[cp, selected], …]` per card, from the card tint.
pub fn grid_selection(ocr: &str, px: Pixels) -> String {
    let lines = overpoke_core::detail::parse_lines(ocr);
    json!(overpoke_core::badges::grid_selection(px.buf, px.width, px.height, px.stride, px.pixel_stride, &lines)).to_string()
}

/// Whether a stored weight/height is possible for a species (for cleaning up old misreads).
pub fn size_plausible(species_id: &str, weight: &str, height: &str) -> bool {
    let Some(g) = gd() else { return true };
    let Some(s) = g.species(species_id) else { return true };
    let (w, h) = overpoke_core::gamedata::plausible_size(s, weight.parse().ok(), height.parse().ok());
    w && h
}

#[cfg(test)]
mod battle_tests {
    use super::*;

    #[test]
    fn matchups_rank_my_party_per_enemy() {
        let mine = r#"[{"id":1,"species":"machamp","cp":1490,"iv":[5,15,15],"shadow":false,"fast":null,"charged":[]},
                       {"id":2,"species":"azumarill","cp":1495,"iv":null,"shadow":false,"fast":null,"charged":[]},
                       {"id":3,"species":"medicham","cp":1497,"iv":[15,15,15],"shadow":false,"fast":"Counter","charged":["Ice Punch"]}]"#;
        let v: Value = serde_json::from_str(&matchups("great", mine, r#"["snorlax","alakazam","nope"]"#, 1)).unwrap();
        let a = v.as_array().unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["mine"].as_array().unwrap().len(), 3);
        let best = &a[0]["mine"][0];
        assert!(best["rating"].as_u64().unwrap() >= a[0]["mine"][2]["rating"].as_u64().unwrap());
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
    }

    #[test]
    fn live_matchup_json() {
        let mine = r#"[{"id":1,"species":"charizard","cp":2553,"iv":null,"shadow":false,"fast":null,"charged":[]},
                       {"id":2,"species":"roserade","cp":2334,"iv":null,"shadow":false,"fast":null,"charged":[]}]"#;
        let v: Value = serde_json::from_str(&live_matchup(mine, "Trevenant", 6615, true, 1)).unwrap();
        assert_eq!(v["enemy"], "trevenant_shadow");
        assert_eq!(v["mine"][0]["speciesName"], "Charizard"); // fire beats grass/ghost
        let b: Value = serde_json::from_str(&battle_screen("0.0354 0.0696 0.3955 0.0828\tPP015DFB587 CP 2553\n0.6013 0.0697 0.7203 0.0829\tCP 2909\n0.8164 0.0701 0.9586 0.0836\tPhantump\n")).unwrap();
        assert_eq!(b["theirName"], "Phantump");
        assert_eq!(b["myCp"], 2553);
    }

    #[test]
    fn grunt_type_counters() {
        // 1 Dec 2026: Bug-type grunt. Fire beats bug; Machamp (fighting, weak to its flying moves) doesn't.
        let mine = r#"[{"id":1,"species":"machamp","cp":3313,"iv":null,"shadow":false,"fast":null,"charged":[]},
                       {"id":2,"species":"charizard","cp":2553,"iv":null,"shadow":false,"fast":null,"charged":[]},
                       {"id":3,"species":"vaporeon","cp":2946,"iv":null,"shadow":false,"fast":null,"charged":[]}]"#;
        let hint = "0.1222 0.5477 0.7749 0.5654\tThese types are super effective against\n0.1254 0.5784 0.4534 0.5960\tBug-type Pokémon.\n";
        assert_eq!(type_hint(hint), "bug");
        let v: Value = serde_json::from_str(&type_counters("bug", 3000, mine, 3)).unwrap();
        assert_eq!(v["picks"][0]["speciesName"], "Charizard");
        assert_eq!(type_counters("nonsense", 3000, mine, 3), "null");
        let p: Value = serde_json::from_str(&battle_party("0.2990 0.5174 0.7010 0.5351\tCHOOSE YOUR PARTY\n0.1375 0.6606 0.3379 0.6844\tCP 2553\n0.4015 0.6605 0.5953 0.6839\tCP 2559\n0.6686 0.6610 0.8587 0.6835\tCP 2032\n0.1125 0.7848 0.8810 0.7994\tPP015DFB587 XX0ETCD5H67 PP016FCC887\n")).unwrap();
        assert_eq!(p[2]["cp"], 2032);
        assert_eq!(p[1]["oid"], 474); // hand-edited names (the two PP) are matched by CP instead
    }

    #[test]
    fn gym_and_raid_json() {
        let v: Value = serde_json::from_str(&gym_screen("0.0322 0.0625 0.2572 0.0785\tHHON6FFFP\n0.0287 0.0809 0.2093 0.1023\tCP 1686\n0.4437 0.0654 0.5531 0.0974\t98\n0.8102 0.0638 0.9647 0.0787\tDhelmise\n0.8197 0.0796 0.9680 0.1006\tCP 329\n")).unwrap();
        assert_eq!((v["kind"].as_str(), v["name"].as_str(), v["cp"].as_u64(), v["timer"].as_u64()), (Some("battle"), Some("Dhelmise"), Some(329), Some(98)));
        let mine = r#"[{"id":1,"species":"charizard","cp":2553,"iv":null,"shadow":false,"fast":null,"charged":[]},
                       {"id":2,"species":"blastoise","cp":2200,"iv":null,"shadow":false,"fast":null,"charged":[]}]"#;
        let c: Value = serde_json::from_str(&gym_counters("DHELMISE", 329, "", mine, 6)).unwrap();
        assert_eq!(c["enemy"], "dhelmise");
        assert_eq!(c["picks"][0]["speciesName"], "Charizard"); // fire beats grass/ghost
        assert!(c["picks"][0]["share"].as_f64().unwrap() > 1.0); // a CP 329 defender falls fast
        let r: Value = serde_json::from_str(&raid_boss("0.31 0.06 0.69 0.10\tCP 54148\n0.35 0.10 0.65 0.13\tMewtwo\n")).unwrap();
        assert_eq!((r["speciesId"].as_str(), r["tier"].as_i64()), (Some("mewtwo"), Some(5)));
        assert_eq!(raid_boss("0.35 0.10 0.65 0.13\tMewtwo\n"), "null");
    }

    #[test]
    fn outlook_json() {
        let v: Value = serde_json::from_str(&raid_outlook(5, r#"[[{"tdo":1000,"seconds":20},{"tdo":1000,"seconds":20}]]"#)).unwrap();
        assert_eq!(v["bossHp"], 15000);
        assert_eq!(v["timeLimit"], 300.0);
        assert!(v["trainers"].as_u64().unwrap() >= 2);
    }
}
