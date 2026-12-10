//! Tests against the embedded game data and values seen on real screenshots.

use overpoke_core::damage::{self, Combatant, PveContext, Stages};
use overpoke_core::gamedata::{embedded, tag, GameData};
use overpoke_core::ivcalc::{self, idx_of, Ivs, ScanInput};
use overpoke_core::types;

fn gd() -> &'static GameData {
    embedded().expect("assets/gamedata.bin missing: run scripts/update-gamedata.sh")
}

fn t(name: &str) -> u8 {
    types::by_name(name).unwrap()
}

#[test]
fn type_chart_matches_game() {
    let c = &gd().chart;
    assert_eq!(types::effectiveness(c, t("fighting"), [t("normal"), types::NONE]), 1.6);
    assert_eq!(types::effectiveness(c, t("ghost"), [t("normal"), types::NONE]), 0.390625);
    // Doduo is Normal/Flying: Fighting is 1.6 × 0.625 = neutral.
    assert_eq!(types::effectiveness(c, t("fighting"), [t("normal"), t("flying")]), 1.0);
    // Ground vs Fire/Rock = 1.6 × 1.6.
    assert!((types::effectiveness(c, t("ground"), [t("fire"), t("rock")]) - 2.56).abs() < 1e-6);
}

#[test]
fn species_and_moves_load() {
    let g = gd();
    let m = g.species("machamp").unwrap();
    assert_eq!((m.base.atk, m.base.def, m.base.sta, m.dex), (234, 159, 207, 68));
    assert!(g.species("machamp_shadow").unwrap().has(tag::SHADOW));
    assert!(g.species("mewtwo").unwrap().has(tag::LEGENDARY));
    assert_eq!(g.species_by_name("DODUO").len(), 1);
    assert!(g.species_by_name("Raichu").len() >= 2, "normal + Alolan");
    assert_eq!(g.species_by_name("Mr. Mime").first().map(|s| s.dex), Some(122));

    let counter = g.move_("COUNTER").unwrap();
    assert!(counter.is_fast && counter.pve.is_some());
    let dp = g.move_("DYNAMIC_PUNCH").unwrap();
    assert!(!dp.is_fast);
    assert!(dp.pve.unwrap().energy_delta < 0);
    // Weather: rain boosts water.
    assert!(g.weather_types("RAINY").contains(&t("water")));
}

#[test]
fn stardust_cost_to_levels() {
    // Real screenshot: freshly caught Doduo shows a 1,900 stardust power-up → level 15–16.5.
    let l = gd().levels_for_stardust(1900, 1.0);
    assert_eq!(l, vec![idx_of(15.0), idx_of(15.5), idx_of(16.0), idx_of(16.5)]);
}

/// Real screenshot: Doduo, CP 527, 65 HP, 1,900 stardust to power up, weather boosted catch.
#[test]
fn solves_real_doduo() {
    let g = gd();
    let s = g.species("doduo").unwrap();
    let levels = g.levels_for_stardust(1900, 1.0);
    let input = ScanInput {
        cp: 527,
        hp: Some(65),
        level_range: Some((*levels.first().unwrap(), *levels.last().unwrap())),
        iv_floor: 4, // weather boosted wild catch
        ..Default::default()
    };
    let c = ivcalc::solve(s.base, &input);
    assert!(!c.is_empty());
    for cand in &c {
        assert_eq!(ivcalc::cp(s.base, cand.iv, cand.level_idx), 527);
    }
}

#[test]
fn pvp_energy_counts() {
    let g = gd();
    let dp = g.move_("DYNAMIC_PUNCH").unwrap();
    assert_eq!(damage::fast_moves_to_charge(g.move_("KARATE_CHOP").unwrap(), dp), 5);
    assert_eq!(damage::fast_moves_to_charge(g.move_("COUNTER").unwrap(), dp), 8);
}

#[test]
fn stab_shadow_and_stages_apply() {
    let g = gd();
    let machamp = g.species("machamp").unwrap();
    let shadow = g.species("machamp_shadow").unwrap();
    let target = Combatant::from_species(g.species("snorlax").unwrap(), Ivs { atk: 15, def: 15, sta: 15 }, idx_of(40.0));
    let iv = Ivs { atk: 15, def: 15, sta: 15 };
    let a = Combatant::from_species(machamp, iv, idx_of(40.0));
    let sa = Combatant::from_species(shadow, iv, idx_of(40.0));
    let counter = g.move_("COUNTER").unwrap();

    let base = damage::pvp_damage(g, counter, &a, &target, Stages::default(), 1.0);
    let shadow_dmg = damage::pvp_damage(g, counter, &sa, &target, Stages::default(), 1.0);
    let buffed = damage::pvp_damage(g, counter, &a, &target, Stages { attacker_atk: 2, defender_def: 0 }, 1.0);
    assert!(shadow_dmg > base && buffed > base, "{base} {shadow_dmg} {buffed}");
    assert_eq!(damage::stage_multiplier(-2), 4.0 / 6.0);

    let normal = damage::pve_damage(g, counter, &a, &target, PveContext::default()).unwrap();
    let weather = damage::pve_damage(g, counter, &a, &target, PveContext { weather_boosted: true, ..Default::default() }).unwrap();
    assert!(weather > normal);

    let bp = damage::breakpoints(g, counter, &a, &target, idx_of(20.0)..=idx_of(50.0), false);
    assert!(bp.len() >= 2 && bp.windows(2).all(|w| w[1].1 > w[0].1), "{bp:?}");
}

#[test]
fn raid_dps_is_sane() {
    let g = gd();
    let m = Combatant::from_species(g.species("machamp").unwrap(), Ivs { atk: 15, def: 15, sta: 15 }, idx_of(40.0));
    let boss_species = g.species("snorlax").unwrap();
    let boss = Combatant {
        level_idx: 0,
        ..Combatant::from_species(boss_species, Ivs { atk: 15, def: 15, sta: 15 }, 0)
    };
    // Use the raid-tier defense directly.
    let (fast, charged) = (g.move_("COUNTER").unwrap(), g.move_("DYNAMIC_PUNCH").unwrap());
    let def = damage::RaidTier::Five.boss_defense(boss_species);
    let fd = damage::pve_damage_raw(g, fast.typ, fast.pve.unwrap().power, m.attack(g), &m.types, def, boss.types, PveContext::default());
    let cd = damage::pve_damage_raw(g, charged.typ, charged.pve.unwrap().power, m.attack(g), &m.types, def, boss.types, PveContext::default());
    let dps = damage::pve_cycle_dps(fast, charged, fd, cd).unwrap();
    assert!((10.0..40.0).contains(&dps), "dps {dps}");
}
