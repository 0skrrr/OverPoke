//! Tracker screens against OCR of real screenshots (friend names/places anonymised).

use overpoke_core::detail::parse_lines;
use overpoke_core::screens::{read, Fact};

fn facts(label: &str) -> Vec<Fact> {
    let p = format!("{}/tests/fixtures/screen_{label}.txt", env!("CARGO_MANIFEST_DIR"));
    // Fixture variants ("gym_detail_wrapped") use the screen label before the variant name.
    let screen = ["gym_detail", "buddy_history", "medal_detail", "research_today"].into_iter().find(|s| label.starts_with(s)).unwrap_or(label);
    read(screen, &parse_lines(&std::fs::read_to_string(p).unwrap()))
}

fn counter(f: &[Fact], key: &str) -> Option<(u32, Option<u32>)> {
    f.iter().find_map(|x| match x {
        Fact::Counter { key: k, value, max } if k == key => Some((*value, *max)),
        _ => None,
    })
}

#[test]
fn tags_and_storage_counters() {
    let f = facts("tags");
    assert_eq!(counter(&f, "storage"), Some((664, Some(775))));
    assert_eq!(counter(&f, "eggs"), Some((11, Some(12))));
    assert!(f.contains(&Fact::TagCount { tag: "Special Events".into(), count: 61 }));
    assert!(f.contains(&Fact::TagCount { tag: "Shiny".into(), count: 12 }));
    assert_eq!(f.iter().filter(|x| matches!(x, Fact::TagCount { .. })).count(), 4);
}

#[test]
fn bag() {
    let f = facts("items");
    assert_eq!(counter(&f, "bag"), Some((1551, Some(1600))));
    assert!(f.contains(&Fact::Item { name: "Max Revive".into(), count: 32 }));
    assert!(f.contains(&Fact::Item { name: "Ultra Ball".into(), count: 648 }), "{f:?}");
    assert!(f.contains(&Fact::Item { name: "Great Ball".into(), count: 338 }));
}

#[test]
fn eggs_grid_and_detail() {
    let f = facts("eggs");
    assert_eq!(f.iter().filter(|x| matches!(x, Fact::Egg { .. })).count(), 11);
    assert!(f.contains(&Fact::Egg { walked: 3.0, km: 7 }));
    assert_eq!(counter(&f, "egg_bonus"), Some((2, Some(3))));
    let d = facts("egg_detail");
    assert_eq!(
        d.last(),
        Some(&Fact::EggDetail {
            walked: 3.0,
            km: 7,
            received_place: Some("Cheonan, Chungcheongnam-do, South Korea".into()),
            received_date: Some("26/09/2026".into()),
        })
    );
}

#[test]
fn friends_list_rows() {
    let f = facts("friends_list");
    assert_eq!(counter(&f, "friends"), Some((108, None)));
    let friends: Vec<&Fact> = f.iter().filter(|x| matches!(x, Fact::Friend { .. })).collect();
    assert!(friends.len() >= 3, "{f:?}");
    assert_eq!(
        friends[0],
        &Fact::Friend { name: "Friend5".into(), nickname: Some("20261118".into()), status: Some("ONLINE".into()), gift_waiting: true }
    );
}

#[test]
fn friend_profile_and_gift_sent() {
    let f = facts("friend_profile");
    assert_eq!(
        f[0],
        Fact::FriendProfile { name: "Friend9".into(), nickname: Some("0L20261123".into()), level: Some(57), xp: Some(1_377_326), gift_sent: true }
    );
    assert!(f.contains(&Fact::TrainerStat { key: "friend:Friend9:Pokémon Caught".into(), value: "12,912".into() }));
}

#[test]
fn gift_postcard() {
    let f = facts("gift_open");
    assert_eq!(
        f,
        vec![Fact::GiftOpened { sender: "Friend10".into(), stop: "Old Town Hall Fountain".into(), place: Some("Springfield, Ohio, United States".into()) }]
    );
}

#[test]
fn trainer_profile() {
    let f = facts("profile_me");
    assert!(f.contains(&Fact::TrainerStat { key: "caught".into(), value: "7,562".into() }));
    assert!(f.contains(&Fact::TrainerStat { key: "start_date".into(), value: "16/06/2019".into() }));
    assert!(f.contains(&Fact::TrainerStat { key: "week_km".into(), value: "3.5 km".into() }));
}

#[test]
fn weather_boosts() {
    assert_eq!(facts("weather"), vec![Fact::Weather { condition: "Partly Cloudy".into(), boosted: vec!["normal".into(), "rock".into()] }]);
}

#[test]
fn storage_grid_cards() {
    let p = format!("{}/tests/fixtures/screen_storage_recent.txt", env!("CARGO_MANIFEST_DIR"));
    let f = read("storage_grid", &parse_lines(&std::fs::read_to_string(p).unwrap()));
    let cards: Vec<(u32, String)> = f
        .iter()
        .filter_map(|x| match x {
            Fact::GridCard { cp, name } => Some((*cp, name.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(cards[0], (535, "Baltoy".into()));
    assert!(cards.contains(&(450, "Gible".into())), "{cards:?}");
    assert!(cards.contains(&(533, "Froakie".into())));
    assert!(cards.contains(&(373, "Jigglypuff".into())));
    assert_eq!(cards.len(), 15);
}

#[test]
fn tag_list_in_order() {
    let f = facts("tags");
    assert!(f.contains(&Fact::TagList { tags: vec!["Special Events".into(), "Dynamax".into(), "Legendary".into(), "Shiny".into()], sheet: false, end: false }), "{f:?}");
}

#[test]
fn tag_assign_sheet_lists_every_tag() {
    let f = facts("tag_assign");
    let Some(Fact::TagList { tags, sheet: true, .. }) = f.iter().find(|x| matches!(x, Fact::TagList { .. })) else { panic!("{f:?}") };
    assert_eq!(tags.len(), 10, "{tags:?}");
    assert_eq!(tags[0], "Special Events");
    assert_eq!(tags[3], "Shiny");
    assert_eq!(tags[9], "XXL");
}

#[test]
fn tag_filtered_storage_reads_query_and_count() {
    let p = format!("{}/tests/fixtures/screen_storage_grid.txt", env!("CARGO_MANIFEST_DIR"));
    let f = read("storage_grid", &parse_lines(&std::fs::read_to_string(p).unwrap()));
    assert!(f.contains(&Fact::StorageSearch { query: "#Mythical".into(), results: 11 }), "{f:?}");
    // One CP is misread in this frame ("ç1369x"): 10 of the 11 cards are readable.
    assert_eq!(f.iter().filter(|x| matches!(x, Fact::GridCard { .. })).count(), 10);
}

#[test]
fn plain_storage_is_not_a_search() {
    let p = format!("{}/tests/fixtures/screen_storage_recent.txt", env!("CARGO_MANIFEST_DIR"));
    let f = read("storage_grid", &parse_lines(&std::fs::read_to_string(p).unwrap()));
    assert!(!f.iter().any(|x| matches!(x, Fact::StorageSearch { .. })), "{f:?}");
}

#[test]
fn typed_search_reads_search_bar() {
    let ocr = "0.4019 0.0464 0.5981 0.0656\tPOKÉMON\n0.4276 0.0755 0.5692 0.0887\t(7)\n0.3812 0.1388 0.6187 0.1592\tQ #Legendary\n";
    let f = read("storage_grid", &parse_lines(ocr));
    assert!(f.contains(&Fact::StorageSearch { query: "#Legendary".into(), results: 7 }), "{f:?}");
}

#[test]
fn keyword_search_is_not_a_tag() {
    let ocr = "0.4019 0.0464 0.5981 0.0656\tPOKÉMON\n0.4276 0.0755 0.5692 0.0887\t(40)\n0.3812 0.1388 0.6187 0.1592\tQ legendary\n";
    let f = read("storage_grid", &parse_lines(ocr));
    assert!(f.contains(&Fact::StorageSearch { query: "legendary".into(), results: 40 }), "{f:?}");
}

#[test]
fn own_profile_is_never_a_friend() {
    let ocr = "0.1511 0.0494 0.2122 0.0654\tME\n0.4210 0.0490 0.5790 0.0658\tFRIENDS\n0.7265 0.0477 0.8683 0.0657\tSOCIAL\n0.0611 0.1323 0.3762 0.1541\tTrainerOne\n0.0643 0.1625 0.3055 0.1788\t& Open Gifts!!\n";
    let l = parse_lines(ocr);
    assert!(read("friend_profile", &l).iter().all(|f| !matches!(f, Fact::FriendProfile { .. })));
    assert!(read("profile_me", &l).contains(&Fact::TrainerStat { key: "name".into(), value: "TrainerOne".into() }));
}

#[test]
fn gym_badge_page_with_defender() {
    let f = facts("gym_detail");
    assert_eq!(
        f,
        vec![Fact::GymBadge {
            name: "Svatý obrázek Panny Marie s Ježíškem Hrobice".into(),
            victories: None,
            time_defended: Some("6h 51m".into()),
            treats: None,
            defending: Some("1d 45:53:59".into()),
        }]
    );
}

#[test]
fn gym_badge_page_wrapped_name_and_swipe() {
    let f = facts("gym_detail_wrapped");
    assert!(matches!(&f[..], [Fact::GymBadge { name, defending: None, .. }] if name == "Základní kámen stezky pro pěší a cyklisty Zlín - Podvesná"), "{f:?}");
    // Mid-swipe: off-centre title, nothing read.
    let p = format!("{}/tests/fixtures/screen_gym_detail_swiping.txt", env!("CARGO_MANIFEST_DIR"));
    assert!(read("gym_detail", &parse_lines(&std::fs::read_to_string(p).unwrap())).is_empty());
}

#[test]
fn gym_badge_grid_names() {
    let f = facts("gym_badges");
    let names: Vec<(String, bool)> = f.iter().filter_map(|x| if let Fact::GymName { name, truncated } = x { Some((name.clone(), *truncated)) } else { None }).collect();
    assert!(names.contains(&("Svatý obrázek Panny Marie s".into(), true)), "{names:?}");
    assert!(names.contains(&("Lípy Svobody".into(), false)), "{names:?}");
    assert!(names.contains(&("Hvozdenská zastavení #1".into(), false)), "{names:?}");
    assert!(names.contains(&("Pop".into(), false)), "{names:?}");
    // "Socha planety u" is cut by the screen edge.
    assert!(!names.iter().any(|n| n.0.starts_with("Socha planety")), "{names:?}");
}

#[test]
fn buddy_history_both_halves() {
    let f = facts("buddy_history");
    let Some(Fact::BuddyHistory { species, days, last_together, caught_date, caught_place, activities }) = f.first() else { panic!("{f:?}") };
    assert_eq!(species, "VOLCANION");
    assert_eq!(*days, Some(8));
    assert_eq!(last_together.as_deref(), Some("15/11/2026 - 23/11/2026"));
    assert_eq!(caught_date.as_deref(), Some("15/11/2026"));
    assert_eq!(caught_place.as_deref(), Some("Veselá, Zlínský kraj, Czechia"));
    assert!(activities.contains(&("walk_km".into(), "43.49".into())), "{activities:?}");
    assert!(activities.contains(&("treats".into(), "16".into())));

    let f = facts("buddy_history_lower");
    let Some(Fact::BuddyHistory { species, days: None, activities, .. }) = f.first() else { panic!("{f:?}") };
    assert_eq!(species, "VOLCANION");
    assert!(activities.contains(&("snapshots".into(), "13".into())), "{activities:?}");
    assert!(activities.contains(&("new_places".into(), "7".into())));

    // Caught date on its own line next to "CAUGHT".
    let f = facts("buddy_history_keldeo");
    let Some(Fact::BuddyHistory { species, caught_date, days, .. }) = f.first() else { panic!("{f:?}") };
    assert_eq!((species.as_str(), caught_date.as_deref(), *days), ("KELDEO", Some("29/11/2025"), Some(4)));
}

/// ML Kit text (phone OCR): "TOTALGYM ACTIVITY" without a space, "Om Os" for 0m 0s.
#[test]
fn gym_page_ml_kit_spacing() {
    let ocr = "0.1500 0.6026 0.3000 0.6121\tVICTORIES\n0.2188 0.6299 0.2313 0.6422\t1\n0.4521 0.0424 0.6083 0.0640\tU Johana\n0.3313 0.5009 0.6896 0.5104\tTOTALGYM ACTIVITY\n0.3958 0.6026 0.6292 0.6121\tTIME DEFENDED\n0.4646 0.6299 0.5646 0.6422\tOm Os\n0.7479 0.6026 0.8562 0.6121\tTREATS\n";
    assert_eq!(
        read("gym_detail", &parse_lines(ocr)),
        vec![Fact::GymBadge { name: "U Johana".into(), victories: Some(1), time_defended: Some("0m 0s".into()), treats: None, defending: None }]
    );
}

/// ML Kit splits "VOLCANION" / "CANDY" into close lines; the species is never "CANDY".
#[test]
fn buddy_lower_half_ml_kit() {
    let ocr = "0.1937 0.0405 0.4708 0.0612\tWalk together\n0.7333 0.0433 0.9146 0.0584\t43.49 km\n0.1479 0.4981 0.2937 0.5104\tVOLCANION\n0.1521 0.5141 0.2354 0.5226\tCANDY\n0.4313 0.4416 0.5667 0.4520\tCANDIES\n";
    let f = read("buddy_history", &parse_lines(ocr));
    assert!(matches!(&f[..], [Fact::BuddyHistory { species, .. }] if species == "VOLCANION"), "{f:?}");
    let ocr = "0.1521 0.5141 0.2354 0.5226\tCANDY\n0.4313 0.4416 0.5667 0.4520\tCANDIES\n";
    assert!(read("buddy_history", &parse_lines(ocr)).is_empty());
}

#[test]
fn grid_names_cut_short_by_ml_kit() {
    let ocr = "0.0675 0.2602 0.2701 0.2762\tSvatý obrázek\n0.0543 0.2771 0.2863 0.2953\tPanny Marie s.\n0.3601 0.4504 0.6109 0.4637\tModern Art Statue on Ná..\n";
    let f = read("gym_badges", &parse_lines(ocr));
    assert!(f.contains(&Fact::GymName { name: "Svatý obrázek Panny Marie s".into(), truncated: true }), "{f:?}");
    assert!(f.contains(&Fact::GymName { name: "Modern Art Statue on Ná".into(), truncated: true }), "{f:?}");
}

#[test]
fn medals() {
    assert_eq!(facts("medal_detail"), vec![Fact::Medal { name: "Jogger".into(), progress: 2844.6, goal: Some(10000) }]);
    // Complete (number on the coin, no goal), an event medal (no number) and mid-swipe (cut title).
    assert_eq!(facts("medal_detail_done"), vec![Fact::Medal { name: "Kanto".into(), progress: 148.0, goal: None }]);
    assert!(facts("medal_detail_event").is_empty());
    assert!(facts("medal_detail_swiping").is_empty());
}

const FRIEND_AT_REST: &str = "0.0477 0.0607 0.3029 0.0824\tFriendOne\n0.0482 0.0856 0.3409 0.1091\t\"20261114\"\n0.0608 0.5000 0.2801 0.5200\tLevel 29\n0.0578 0.5250 0.2638 0.5450\t107,004 XP\n0.4051 0.5087 0.7170 0.5205\tFRIENDSHIP LEVEL\n0.0899 0.6989 0.2895 0.7168\tSEND GIFT\n0.4337 0.7000 0.5663 0.7172\tTRADE\n0.3537 0.7585 0.6367 0.7704\tTOTAL ACTIVITY\n0.1000 0.8430 0.3500 0.8563\tDistance Walked\n0.7000 0.8430 0.8500 0.8563\t312.9\n";

#[test]
fn friend_page_checks() {
    use overpoke_core::screens::content_label;
    let l = parse_lines(FRIEND_AT_REST);
    // Whatever the classifier guessed, the text says it's a friend's page…
    assert_eq!(content_label(&l), Some("friend_profile"));
    assert!(matches!(&read("friend_profile", &l)[..], [Fact::FriendProfile { name, level: Some(29), .. }, ..] if name == "FriendOne"));
    // …and it's never read as the user's own profile.
    assert!(read("profile_me", &l).iter().all(|f| !matches!(f, Fact::TrainerStat { .. })));
    // Mid-swipe (everything shifted right): nothing is saved.
    let shifted = FRIEND_AT_REST.replace("0.3537 0.7585 0.6367", "0.4277 0.7585 0.7106");
    assert!(read("friend_profile", &parse_lines(&shifted)).is_empty());
}

/// ML Kit text for medal pages: the slash read as "1", and a mid-swipe frame.
#[test]
fn medals_ml_kit() {
    let jogger = "0.4771 0.0772 0.6792 0.1055\tJogger\n0.3938 0.1177 0.7667 0.1365\tExplore 10,000 km.\n0.4125 0.2476 0.7396 0.2900\t2,844.6\n0.4958 0.2966 0.6625 0.3145\t110,000\n";
    assert_eq!(read("medal_detail", &parse_lines(jogger)), vec![Fact::Medal { name: "Jogger".into(), progress: 2844.6, goal: Some(10000) }]);
    let swipe = "0.0188 0.0763 0.7021 0.1045\tiny Pokémon Collector\n0.0896 0.1177 0.5833 0.1328\tCatch 100 XXS Pokémon.\n0.2792 0.2505 0.3833 0.2853\t31\n0.2854 0.2966 0.3833 0.3126\t/100\n0.9333 0.0772 0.9854 0.0998\tJu\n";
    assert!(read("medal_detail", &parse_lines(swipe)).is_empty());
    // Big "5" missed, "/20" read as "120": not a progress number (too small), so nothing.
    let idol = "0.4695 0.0770 0.5981 0.1032\tldol\n0.1605 0.1166 0.9103 0.1381\tBecome Best Friends with 20 Trainers.\n0.4887 0.2965 0.5756 0.3154\t120\n";
    assert!(read("medal_detail", &parse_lines(idol)).is_empty());
    let idol = "0.4695 0.0770 0.5981 0.1032\tldol\n0.1605 0.1166 0.9103 0.1381\tBecome Best Friends with 20 Trainers.\n0.5048 0.2500 0.5659 0.2863\t5\n0.4887 0.2965 0.5756 0.3154\t120\n";
    assert_eq!(read("medal_detail", &parse_lines(idol)), vec![Fact::Medal { name: "Idol".into(), progress: 5.0, goal: Some(20) }]);
}

#[test]
fn friend_scrolled_name_off_screen() {
    let ocr = FRIEND_AT_REST.replace("FriendOne", "& Raichu").replace("\"20261114\"", "Level 57");
    assert!(read("friend_profile", &parse_lines(&ocr)).iter().all(|f| !matches!(f, Fact::FriendProfile { .. })));
}

#[test]
fn transfer_dialog_and_select_mode() {
    assert_eq!(facts("transfer_dialog"), vec![Fact::TransferConfirm { count: Some(8), name: None }]);
    let one = "0.2184 0.3502 0.7848 0.3738\tDo you want to transfer Wooloo\n0.2026 0.3821 0.8039 0.4084\tto the professor?\n";
    assert_eq!(read("transfer_dialog", &parse_lines(one)), vec![Fact::TransferConfirm { count: None, name: Some("Wooloo".into()) }]);
    assert_eq!(overpoke_core::screens::content_label(&parse_lines(one)), Some("transfer_dialog"));
    let p = format!("{}/tests/fixtures/screen_storage_select.txt", env!("CARGO_MANIFEST_DIR"));
    let f = read("storage_grid", &parse_lines(&std::fs::read_to_string(p).unwrap()));
    assert!(f.contains(&Fact::SelectMode { selected: Some(7) }), "{f:?}");
    assert!(f.contains(&Fact::GridCard { cp: 214, name: "XX00N72F953".into() }), "{f:?}");
}

/// ML Kit on multi-select storage merges neighbouring names into one line: each card must get
/// the name in its own column (a wrong one would mark the wrong Pokémon as transferred).
#[test]
fn merged_grid_names_ml_kit() {
    let ocr = "0.1104 0.3804 0.2396 0.4030\tcP214\n0.0583 0.4896 0.6208 0.5028\tXX0ON72F953 XX0OP4F4W51\n0.4271 0.3804 0.5542 0.4021\tCP 232\n0.7521 0.3804 0.8687 0.4049\tcP 301\n0.6854 0.4896 0.9438 0.5047\tXX00QD89Z67\n0.1104 0.5424 0.2375 0.5669\tCP605\n0.4271 0.5443 0.5604 0.5631\tcP 103\n0.7417 0.5424 0.8750 0.5669\tCp490\n0.0604 0.6525 0.9396 0.6667\tXX0OR688P49 XX0OD13CM36 XX00CE87Y64\n";
    let cards: Vec<(u32, String)> = read("storage_grid", &parse_lines(ocr))
        .into_iter()
        .filter_map(|f| if let Fact::GridCard { cp, name } = f { Some((cp, name)) } else { None })
        .collect();
    for want in [(214, "XX0ON72F953"), (232, "XX0OP4F4W51"), (301, "XX00QD89Z67"), (605, "XX0OR688P49"), (103, "XX0OD13CM36"), (490, "XX00CE87Y64")] {
        assert!(cards.contains(&(want.0, want.1.into())), "{want:?} in {cards:?}");
    }
}

#[test]
fn tag_editing_screens() {
    use overpoke_core::screens::content_label;
    let dlg = "0.20 0.40 0.80 0.42\tAre you sure you want to delete\n0.30 0.43 0.70 0.45\tthe testDelete tag?\n0.20 0.48 0.80 0.50\tThis tag will be removed from the\n0.40 0.60 0.60 0.62\tDELETE\n0.40 0.65 0.60 0.67\tCANCEL\n";
    let l = parse_lines(dlg);
    assert_eq!(content_label(&l), Some("tag_delete_dialog"));
    assert_eq!(read("tag_delete_dialog", &l), vec![Fact::TagDeleteConfirm { tag: "testDelete".into() }]);
    // End of the Tags tab ("TIPS / LEARN MORE").
    let end = "0.0899 0.4067 0.2927 0.4305\tSTTTSA\n0.0928 0.4364 0.5311 0.4567\t34 Pokémon have this tag.\n0.0965 0.6381 0.1929 0.6599\tKve\n0.0928 0.6661 0.5087 0.6877\t2 Pokémon have this tag.\n0.4630 0.7413 0.5338 0.7544\tTIPS\n";
    assert!(read("tags", &parse_lines(end)).contains(&Fact::TagList { tags: vec!["STTTSA".into(), "Kve".into()], sheet: false, end: true }));
    assert_eq!(content_label(&parse_lines(end)), Some("tags"));
    // The sheet's "+ Add New Tag" is the end, not a tag.
    let sheet = "0.3408 0.0727 0.6559 0.0916\tTAG 1 POKÉMON\n0.0707 0.2541 0.4244 0.2792\t• Kve\n0.0707 0.3093 0.4244 0.3345\t+ Add New Tag\n0.4308 0.8545 0.5692 0.8780\tDONE\n";
    assert_eq!(read("tag_assign", &parse_lines(sheet)), vec![Fact::TagList { tags: vec!["Kve".into()], sheet: true, end: true }]);
    assert_eq!(content_label(&parse_lines("0.40 0.05 0.60 0.07\tCREATE TAG\n0.08 0.14 0.2 0.16\tName\n")), Some("tag_edit"));
}

#[test]
fn gym_defenders_on_the_today_tab() {
    let f = facts("research_today_complete");
    let Some(Fact::GymDefenders { defenders, complete }) = f.iter().find(|x| matches!(x, Fact::GymDefenders { .. })) else { panic!("{f:?}") };
    assert!(*complete);
    assert_eq!(defenders.len(), 4);
    assert_eq!(defenders[0], (Some("TTSA".into()), "34:05:52:28".into()));
    // Cut off at the bottom (no "Power Spots" heading yet): not complete.
    let f = facts("research_today");
    let Some(Fact::GymDefenders { defenders, complete }) = f.iter().find(|x| matches!(x, Fact::GymDefenders { .. })) else { panic!("{f:?}") };
    assert!(!*complete);
    assert!(defenders.iter().any(|d| d.0.as_deref() == Some("LI")), "{defenders:?}");
}

/// ML Kit: the typed search box from the left edge ("< Q lucario") and the result count "a (3)".
#[test]
fn typed_species_search_ml_kit() {
    let ocr = "0.4042 0.0452 0.5917 0.0621\tPOKÉMON\n0.4500 0.0744 0.5188 0.0876\ta (3)\n0.0833 0.1356 0.3667 0.1591\t< Q lucario\n0.3021 0.1987 0.7750 0.2100\tSHOW EVOLUTIONARY LINE\n";
    assert!(read("storage_grid", &parse_lines(ocr)).contains(&Fact::StorageSearch { query: "lucario".into(), results: 3 }));
}

#[test]
fn grid_cp_misread_as_ce() {
    let ocr = "0.7292 0.2326 0.8917 0.2514\tce 1540\n0.7417 0.3390 0.8583 0.3512\t•TTSA\n";
    assert!(read("storage_grid", &parse_lines(ocr)).contains(&Fact::GridCard { cp: 1540, name: "TTSA".into() }));
}

/// A friend's page sliding in over the user's own profile: the ME / FRIENDS / SOCIAL tabs are
/// still drawn, but it's the friend's page (friendship level, SEND GIFT). Their name must never be
/// taken as the user's ("SirGobbo" was removed from the friends as "that's you").
#[test]
fn friend_page_under_profile_tabs() {
    use overpoke_core::screens::content_label;
    let text = std::fs::read_to_string(format!("{}/tests/fixtures/screen_friend_sliding_in.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let l = parse_lines(&text);
    assert_eq!(content_label(&l), Some("friend_profile"));
    assert!(read("profile_me", &l).iter().all(|f| !matches!(f, Fact::TrainerStat { .. })));
}

#[test]
fn battle_parties() {
    let read = |k: &str| overpoke_core::screens::battle_parties(&overpoke_core::detail::parse_lines(
        &std::fs::read_to_string(format!("{}/tests/fixtures/parties_{k}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap(),
    ));
    use overpoke_core::screens::Fact::BattleParty;
    // Names merged on one line are split into the 3 columns.
    let f = read("110743");
    assert_eq!(f, vec![BattleParty { league: Some("master".into()), name: "Master01".into(), members: vec![
        (3313, Some("HHO3QFFFH".into())), (2467, Some("RRO3SFCFH93".into())), (2469, Some("PPO3TFDEJG40".into())),
    ] }]);
    // Under Gyms & Raids, the game's "Recommended Battle Party" below is left out.
    let f = read("110753");
    assert_eq!(f.len(), 1);
    assert!(matches!(&f[0], BattleParty { league: Some(l), name, members } if l == "raids" && name == "RaidDragon01" && members[1] == (2547, Some("RRONRDDFT91".into()))));
    // Names scrolled off: CPs only.
    assert!(matches!(&read("110735")[0], BattleParty { name, members, .. } if name == "Ultra01" && members.iter().all(|m| m.1.is_none())));
    // Two "Recommended" cards: the first one's names row isn't the second one's party name.
    assert!(read("110800").is_empty(), "{:?}", read("110800"));
    // The party editor ("SELECT YOUR POKÉMON!") isn't the list.
    assert!(read("110812").is_empty());
}
