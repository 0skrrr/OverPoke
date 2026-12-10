//! Gym battle screens (real OCR of audit frames; trainer and place names anonymised) and raid
//! boss screens (hand-written in the same format: no raid frames had been recorded yet).

use overpoke_core::damage::RaidTier;
use overpoke_core::detail::{parse_lines, Line};
use overpoke_core::gamedata::embedded;
use overpoke_core::gym::{self, GymScreen};
use overpoke_core::raid_screen;

fn lines(name: &str) -> Vec<Line> {
    let p = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    parse_lines(&std::fs::read_to_string(p).unwrap())
}

fn defender(name: &str, cp: u32) -> GymScreen {
    GymScreen::Defender { name: name.into(), cp }
}

#[test]
fn gym_lobby_lists_the_defenders() {
    // "OPPONENTS CP 329 CP 236 … GO BATTLE! Recommended Battle Party CP 1686 …": only the two
    // defenders, not my recommended party below.
    assert_eq!(gym::read(&lines("gym_lobby")), Some(GymScreen::Lobby { defenders: vec![329, 236] }));
    // Still sliding in: only "GO BATTLE!" readable.
    assert_eq!(gym::read(&lines("gym_lobby_loading")), Some(GymScreen::Lobby { defenders: vec![] }));
}

#[test]
fn gym_vs_and_next_up_name_the_defender() {
    // "DHELMISE • •" / "CP 329" / "O BATTLES WON" top left; my "CP 1686 · 5 BATTLES WON" bottom right.
    assert_eq!(gym::read(&lines("gym_vs")), Some(defender("DHELMISE", 329)));
    assert_eq!(gym::read(&lines("gym_next_up")), Some(defender("DECIDUEYE", 236)));
}

#[test]
fn gym_battle_top_bar() {
    let b = gym::read(&lines("gym_battle")).unwrap();
    assert_eq!(
        b,
        GymScreen::Battle { my_name: Some("HHON6FFFP".into()), my_cp: Some(1686), timer: Some(98), name: "Dhelmise".into(), cp: 329 }
    );
    // The timer bubble isn't always read; the defender still is.
    match gym::read(&lines("gym_battle_no_timer")).unwrap() {
        GymScreen::Battle { timer, name, cp, my_cp, .. } => assert_eq!((timer, name.as_str(), cp, my_cp), (None, "Dhelmise", 329, Some(1686))),
        other => panic!("{other:?}"),
    }
    // Second defender, name with a leading bullet ("• Decidueye").
    match gym::read(&lines("gym_battle_next")).unwrap() {
        GymScreen::Battle { timer, name, cp, .. } => assert_eq!((timer, name.as_str(), cp), (Some(97), "Decidueye", 236)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn gym_won_and_not_a_gym() {
    assert_eq!(gym::read(&lines("gym_won")), Some(GymScreen::Won));
    // The gym screen itself (defender on top, "Walk closer…"): nothing to fight yet.
    assert_eq!(gym::read(&lines("gym_screen_defender")), None);
    // A league party screen isn't a gym screen.
    assert_eq!(gym::read(&lines("parties_110735")), None);
}

#[test]
fn raid_boss_species_and_tier_from_cp() {
    let g = embedded().unwrap();
    let b = raid_screen::read(g, &lines("raid_boss_synthetic")).unwrap();
    assert_eq!((b.species.id.as_str(), b.cp, b.tier, b.tier_from_cp), ("mewtwo", Some(54148), RaidTier::Five, true));
    // Lobby: a bare boss CP; one of my own party is also a Machamp, further down.
    let b = raid_screen::read(g, &lines("raid_lobby_synthetic")).unwrap();
    assert_eq!((b.species.id.as_str(), b.cp, b.tier), ("machamp", Some(19707), RaidTier::Three));
}

#[test]
fn raid_boss_without_cp_needs_raid_words() {
    let g = embedded().unwrap();
    let b = raid_screen::read(g, &lines("raid_mega_no_cp_synthetic")).unwrap();
    assert_eq!((b.species.id.as_str(), b.tier, b.tier_from_cp), ("gengar_mega", RaidTier::Mega, false));
    // A gym defender's CP never fits a raid tier, and a gym screen has no raid words.
    assert!(raid_screen::read(g, &lines("gym_screen_defender")).is_none());
    assert!(raid_screen::read(g, &lines("gym_battle")).is_none());
    assert!(raid_screen::read(g, &lines("gym_lobby")).is_none());
}
