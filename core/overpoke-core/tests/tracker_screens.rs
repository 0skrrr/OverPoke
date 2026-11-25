//! Tracker screens against OCR of real screenshots (friend names/places anonymised).

use overpoke_core::detail::parse_lines;
use overpoke_core::screens::{read, Fact};

fn facts(label: &str) -> Vec<Fact> {
    let p = format!("{}/tests/fixtures/screen_{label}.txt", env!("CARGO_MANIFEST_DIR"));
    read(label, &parse_lines(&std::fs::read_to_string(p).unwrap()))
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
    assert!(f.contains(&Fact::TagList { tags: vec!["Special Events".into(), "Dynamax".into(), "Legendary".into(), "Shiny".into()], sheet: false }), "{f:?}");
}

#[test]
fn tag_assign_sheet_lists_every_tag() {
    let f = facts("tag_assign");
    let Some(Fact::TagList { tags, sheet: true }) = f.iter().find(|x| matches!(x, Fact::TagList { .. })) else { panic!("{f:?}") };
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
