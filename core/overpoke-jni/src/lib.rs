//! JNI bridge for the Android app. Kept tiny: no allocations on the per-frame path.
//!
//! Kotlin side: `app.overpoke.core.NativeCore`.

mod query;

use std::sync::{Mutex, OnceLock};

use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use overpoke_core::classify::Classifier;
use overpoke_core::thumb::{self, Thumb};

static TEMPLATES: &[u8] = include_bytes!("../../overpoke-core/assets/templates.bin");

/// Frames further than this from every template are "unknown" (other apps, animations).
const MAX_CLASS_DISTANCE: u32 = 40;
/// Thumbnails closer than this to the previous frame count as "unchanged".
const CHANGE_THRESHOLD: u32 = 2;

fn classifier() -> &'static Classifier {
    static C: OnceLock<Classifier> = OnceLock::new();
    C.get_or_init(|| Classifier::from_bytes(TEMPLATES).unwrap_or_else(|| Classifier::new(vec![], vec![])))
}

static LAST: Mutex<Option<Thumb>> = Mutex::new(None);
/// Thumbnails of unknown screens already saved for training, to avoid saving near-duplicates.
static SAVED_UNKNOWN: Mutex<Vec<Thumb>> = Mutex::new(Vec::new());
/// Unknown screens closer than this to an already-saved one are skipped.
const SAVE_DEDUPE_DISTANCE: u32 = 6;

/// Analyse one frame.
///
/// Returns a packed `long`:
/// - bits 0..32  : distance to the nearest template
/// - bits 32..48 : index of the nearest screen label (0xFFFF if there are no templates)
/// - bit  48     : 1 if the frame changed since the previous call
/// - bit  49     : 1 if the nearest label is close enough to be trusted ("known screen")
/// - returns -1 if the buffer is invalid.
#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_analyzeFrame(
    env: JNIEnv,
    _class: JClass,
    buffer: JByteBuffer,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
) -> jlong {
    let (Ok(ptr), Ok(cap)) = (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) else {
        return -1;
    };
    // SAFETY: the buffer is a live direct ByteBuffer owned by the caller for the duration of
    // this call (ImageReader plane), and `cap` is its capacity.
    let data = unsafe { std::slice::from_raw_parts(ptr, cap) };
    let Some(t) = thumb::thumbnail(data, width as usize, height as usize, row_stride as usize, pixel_stride as usize)
    else {
        return -1;
    };

    let changed = {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let changed = last.as_ref().is_none_or(|p| thumb::distance(p, &t) > CHANGE_THRESHOLD);
        *last = Some(t);
        changed
    };

    let p = classifier().classify(&t, u32::MAX);
    let label = p.label.unwrap_or(0xFFFF) as i64;
    let known = p.label.is_some() && p.distance <= MAX_CLASS_DISTANCE;
    (p.distance as i64) | (label << 32) | ((changed as i64) << 48) | ((known as i64) << 49)
}

/// Newline-separated label names; index matches `analyzeFrame` label bits.
#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_labels(env: JNIEnv, _class: JClass) -> jstring {
    let s = classifier().labels.join("\n");
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

// ---------------------------------------------------------------- viewer queries (JSON)

fn ret(env: &JNIEnv, s: String) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn arg(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(String::from).unwrap_or_default()
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_speciesIndex(env: JNIEnv, _c: JClass) -> jstring {
    ret(&env, query::species_index())
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_speciesDetail(mut env: JNIEnv, _c: JClass, id: JString) -> jstring {
    let id = arg(&mut env, &id);
    ret(&env, query::species_detail(&id))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_ivSolve(
    mut env: JNIEnv,
    _c: JClass,
    id: JString,
    cp: jint,
    hp: jint,
    stardust: jint,
    iv_floor: jint,
    kind: jint,
) -> jstring {
    let id = arg(&mut env, &id);
    ret(&env, query::iv_solve(&id, cp.max(0) as u32, hp.max(0) as u32, stardust.max(0) as u32, iv_floor.clamp(0, 15) as u8, kind.clamp(0, 3) as u8))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_typeChart(env: JNIEnv, _c: JClass) -> jstring {
    ret(&env, query::type_chart())
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_dataSource(env: JNIEnv, _c: JClass) -> jstring {
    ret(&env, query::data_source())
}

/// Called for a stable unknown frame: returns true (and remembers it) if it is not a near-duplicate
/// of an unknown screen saved earlier this session.
#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_claimUnknownSave(_env: JNIEnv, _c: JClass) -> jni::sys::jboolean {
    let Some(t) = *LAST.lock().unwrap_or_else(|e| e.into_inner()) else { return 0 };
    let mut saved = SAVED_UNKNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if saved.iter().any(|s| thumb::distance(s, &t) < SAVE_DEDUPE_DISTANCE) {
        return 0;
    }
    saved.push(t);
    1
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_scanDetail(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::scan_detail(&ocr))
}

/// Detail page (+ appraisal bars when visible). `buffer` is the frame the OCR came from.
#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_scanScreen(
    mut env: JNIEnv,
    _c: JClass,
    ocr: JString,
    buffer: JByteBuffer,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
    prefer: JString,
) -> jstring {
    let ocr = arg(&mut env, &ocr);
    let prefer = arg(&mut env, &prefer);
    let px = match (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) {
        // SAFETY: live direct ByteBuffer owned by the caller for the duration of this call.
        (Ok(ptr), Ok(cap)) if !ptr.is_null() => Some(query::Pixels {
            buf: unsafe { std::slice::from_raw_parts(ptr, cap) },
            width: width as usize,
            height: height as usize,
            stride: row_stride as usize,
            pixel_stride: pixel_stride as usize,
        }),
        _ => None,
    };
    ret(&env, query::scan_screen(&ocr, px, &prefer))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_gymTier(
    mut env: JNIEnv,
    _c: JClass,
    ocr: JString,
    buffer: JByteBuffer,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
) -> jint {
    let ocr = arg(&mut env, &ocr);
    match (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) {
        // SAFETY: live direct ByteBuffer owned by the caller for the duration of this call.
        (Ok(ptr), Ok(cap)) if !ptr.is_null() => query::gym_tier(
            &ocr,
            query::Pixels {
                buf: unsafe { std::slice::from_raw_parts(ptr, cap) },
                width: width as usize,
                height: height as usize,
                stride: row_stride as usize,
                pixel_stride: pixel_stride as usize,
            },
        ),
        _ => -1,
    }
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_gridSelection(
    mut env: JNIEnv,
    _c: JClass,
    ocr: JString,
    buffer: JByteBuffer,
    width: jint,
    height: jint,
    row_stride: jint,
    pixel_stride: jint,
) -> jstring {
    let ocr = arg(&mut env, &ocr);
    let out = match (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) {
        // SAFETY: live direct ByteBuffer owned by the caller for the duration of this call.
        (Ok(ptr), Ok(cap)) if !ptr.is_null() => query::grid_selection(
            &ocr,
            query::Pixels {
                buf: unsafe { std::slice::from_raw_parts(ptr, cap) },
                width: width as usize,
                height: height as usize,
                stride: row_stride as usize,
                pixel_stride: pixel_stride as usize,
            },
        ),
        _ => "[]".to_string(),
    };
    ret(&env, out)
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_sizePlausible(mut env: JNIEnv, _c: JClass, species: JString, weight: JString, height: JString) -> jni::sys::jboolean {
    let (s, w, h) = (arg(&mut env, &species), arg(&mut env, &weight), arg(&mut env, &height));
    query::size_plausible(&s, &w, &h) as jni::sys::jboolean
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_contentLabel(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::content_label(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_scanFacts(mut env: JNIEnv, _c: JClass, label: JString, ocr: JString) -> jstring {
    let label = arg(&mut env, &label);
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::scan_facts(&label, &ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_scanEncounter(
    mut env: JNIEnv,
    _c: JClass,
    ocr: JString,
    source: JString,
    boosted: JString,
) -> jstring {
    let (ocr, source, boosted) = (arg(&mut env, &ocr), arg(&mut env, &source), arg(&mut env, &boosted));
    ret(&env, query::scan_encounter(&ocr, &source, &boosted))
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_app_overpoke_core_NativeCore_suggestName(
    mut env: JNIEnv,
    _c: JClass,
    atk: jint,
    def: jint,
    sta: jint,
    great: jint,
    ultra: jint,
    flags: jint,
    oid: jint,
    purpose: JString,
    xx_below: jint,
    raid_min: jint,
    pvp_limit: jint,
    keep_special: jboolean,
) -> jstring {
    let purpose = arg(&mut env, &purpose);
    let c = |v: jint| v.clamp(0, 15) as u8;
    let rules = overpoke_core::naming::Rules {
        xx_below_pct: xx_below.clamp(0, 100) as u8,
        raid_min_pct: raid_min.clamp(0, 101) as u8,
        pvp_rank_limit: pvp_limit.clamp(0, 4096) as u16,
        keep_special: keep_special != 0,
    };
    ret(&env, query::suggest_name(c(atk), c(def), c(sta), great, ultra, flags.max(0) as u32, oid.clamp(0, 32767) as u16, &purpose, rules))
}

/// Vivillon pattern of an icon fingerprint (JSON array) among learned ones (JSON
/// `[[pattern, [fingerprint…]], …]`): the pattern index, or -1 when none learned is close.
#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_classifyPattern(mut env: JNIEnv, _c: JClass, fp: JString, learned: JString) -> jni::sys::jint {
    let fp: Vec<f32> = serde_json::from_str(&arg(&mut env, &fp)).unwrap_or_default();
    let learned: Vec<(usize, Vec<f32>)> = serde_json::from_str(&arg(&mut env, &learned)).unwrap_or_default();
    overpoke_core::vivillon::classify(&fp, &learned).map_or(-1, |p| p as i32)
}

/// Parse an OverPoke nickname: JSON {oid, iv, purpose} or "null" (check character must match).
#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_parseName(mut env: JNIEnv, _c: JClass, name: JString) -> jstring {
    let name = arg(&mut env, &name);
    let out = overpoke_core::naming::parse(&name)
        .map(|p| serde_json::json!({ "oid": p.oid, "iv": [p.iv.atk, p.iv.def, p.iv.sta], "purpose": p.purpose.letter().to_string() }).to_string())
        .unwrap_or_else(|| "null".into());
    ret(&env, out)
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_raidCounters(
    mut env: JNIEnv,
    _c: JClass,
    boss: JString,
    tier: jint,
    weather: JString,
    owned: JString,
    n: jint,
) -> jstring {
    let (boss, weather, owned) = (arg(&mut env, &boss), arg(&mut env, &weather), arg(&mut env, &owned));
    ret(&env, query::raid_counters(&boss, tier, &weather, &owned, n.clamp(1, 30) as usize))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_gymScreen(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::gym_screen(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_gymCounters(
    mut env: JNIEnv,
    _c: JClass,
    name: JString,
    cp: jint,
    weather: JString,
    owned: JString,
    n: jint,
) -> jstring {
    let (name, weather, owned) = (arg(&mut env, &name), arg(&mut env, &weather), arg(&mut env, &owned));
    ret(&env, query::gym_counters(&name, cp.max(0) as u32, &weather, &owned, n.clamp(1, 30) as usize))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_raidBoss(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::raid_boss(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_raidOutlook(mut env: JNIEnv, _c: JClass, tier: jint, parties: JString) -> jstring {
    let parties = arg(&mut env, &parties);
    ret(&env, query::raid_outlook(tier, &parties))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_matchups(mut env: JNIEnv, _c: JClass, league: JString, mine: JString, enemies: JString, shields: jint) -> jstring {
    let (league, mine, enemies) = (arg(&mut env, &league), arg(&mut env, &mine), arg(&mut env, &enemies));
    ret(&env, query::matchups(&league, &mine, &enemies, shields.clamp(0, 2) as u8))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_battleScreen(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::battle_screen(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_battleParty(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::battle_party(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_typeHint(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::type_hint(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_typeCounters(mut env: JNIEnv, _c: JClass, typ: JString, cp: jint, owned: JString, n: jint) -> jstring {
    let (typ, owned) = (arg(&mut env, &typ), arg(&mut env, &owned));
    ret(&env, query::type_counters(&typ, cp.max(0) as u32, &owned, n.clamp(1, 30) as usize))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_liveMatchup(
    mut env: JNIEnv,
    _c: JClass,
    mine: JString,
    their_name: JString,
    their_cp: jint,
    rocket: jni::sys::jboolean,
    shields: jint,
) -> jstring {
    let (mine, name) = (arg(&mut env, &mine), arg(&mut env, &their_name));
    ret(&env, query::live_matchup(&mine, &name, their_cp.max(0) as u32, rocket != 0, shields.clamp(0, 2) as u8))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_leagueTeam(mut env: JNIEnv, _c: JClass, league: JString, owned: JString, n: jint, ready: jni::sys::jboolean) -> jstring {
    let (league, owned) = (arg(&mut env, &league), arg(&mut env, &owned));
    ret(&env, query::league_team(&league, &owned, n.clamp(1, 12) as usize, ready != 0))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_scanScrolled(mut env: JNIEnv, _c: JClass, ocr: JString, species: JString) -> jstring {
    let (ocr, species) = (arg(&mut env, &ocr), arg(&mut env, &species));
    ret(&env, query::scan_scrolled(&ocr, &species))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_findNames(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::find_names(&ocr))
}

#[no_mangle]
pub extern "system" fn Java_app_overpoke_core_NativeCore_identifyPartial(mut env: JNIEnv, _c: JClass, ocr: JString) -> jstring {
    let ocr = arg(&mut env, &ocr);
    ret(&env, query::identify_partial(&ocr))
}
