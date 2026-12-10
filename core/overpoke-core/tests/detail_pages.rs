//! Detail-page reading against OCR of real screenshots (tests/fixtures, made with tools/ocr.swift).

use overpoke_core::detail::{parse_lines, read_page, resolve};
use overpoke_core::gamedata::embedded;
use overpoke_core::ivcalc::{idx_of, Ivs};

fn lines(name: &str) -> Vec<overpoke_core::detail::Line> {
    let p = format!("{}/tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    parse_lines(&std::fs::read_to_string(p).unwrap())
}

#[test]
fn swadloon_page() {
    let l = lines("detail_210851");
    let p = read_page(&l);
    assert_eq!(p.cp, Some(192), "CP merged with candy fly-in");
    assert_eq!((p.hp, p.hp_max), (Some(48), Some(48)));
    assert_eq!(p.name.as_deref(), Some("Swadloon"));
    assert_eq!(p.weight.as_deref(), Some("3.07"));
    assert_eq!(p.height.as_deref(), Some("0.41"));
    assert_eq!(p.candy.as_deref(), Some("SEWADDLE"), "candy split over two lines");
    assert_eq!(p.stardust_cost, Some(600));
    assert_eq!(p.types.len(), 2);
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "swadloon");
    assert!(!s.candidates.is_empty());
    assert_eq!(s.moves, vec!["Bug Bite", "Silver Wind"]);
}

#[test]
fn doduo_page() {
    let l = lines("detail_204858");
    let p = read_page(&l);
    assert_eq!(p.cp, Some(527));
    assert_eq!(p.stardust_cost, Some(1900));
    assert_eq!(p.candy.as_deref(), Some("DODUO"));
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "doduo");
    assert!(s.candidates.iter().all(|c| (idx_of(15.0)..=idx_of(16.5)).contains(&c.level_idx)));
}

#[test]
fn lucky_machamp_with_nickname_resolves_by_candy() {
    let l = lines("detail_203351");
    let p = read_page(&l);
    assert!(p.lucky);
    assert_eq!(p.cp, Some(2469));
    assert_eq!(p.stardust_cost, Some(2250));
    assert_eq!(p.tags, vec!["Special Events", "Shiny"]);
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "machamp");
    assert!(
        s.candidates.iter().any(|c| c.iv == Ivs { atk: 15, def: 13, sta: 14 } && c.level_idx == idx_of(28.5)),
        "{:?}",
        s.candidates
    );
    assert_eq!(s.moves, vec!["Karate Chop", "Close Combat"]);
}

#[test]
fn xxl_machamp_heaviest_label() {
    let l = lines("detail_203342");
    let p = read_page(&l);
    assert_eq!(p.cp, Some(1680));
    assert_eq!(p.name.as_deref(), Some("SE"));
    assert_eq!(p.weight.as_deref(), Some("210.88"));
    assert_eq!(p.stardust_cost, Some(2500));
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "machamp");
}

#[test]
fn gengar_with_mega_tag() {
    let l = lines("detail_203346");
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "gengar");
    assert_eq!(s.page.tags, vec!["Special Events", "Mega"]);
    // Nickname says ⑮⑭⑪.
    assert!(s.candidates.iter().any(|c| c.iv == Ivs { atk: 15, def: 14, sta: 11 }), "{:?}", s.candidates);
}

/// Real appraisal bars (cropped screenshot): lucky Machamp ⑮⑬⑭.
#[test]
fn appraisal_bars_machamp() {
    use overpoke_core::appraisal::read_bars;
    let dir = env!("CARGO_MANIFEST_DIR");
    let img = image::open(format!("{dir}/tests/fixtures/appraisal_bars_203359.png")).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    let l = lines("appraisal_203359");
    assert_eq!(read_bars(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &l), Some([15, 13, 14]));
}

#[test]
fn appraisal_bars_touched_by_popup() {
    use overpoke_core::appraisal::read_bars;
    let dir = env!("CARGO_MANIFEST_DIR");
    let img = image::open(format!("{dir}/tests/fixtures/appraisal_bars_popup.png")).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    let l = parse_lines("0.1151 0.0634 0.2193 0.1577\tAttack\n0.1158 0.3306 0.2412 0.4135\tDefense\n0.1158 0.5901 0.1640 0.6825\tHP\n");
    assert_eq!(read_bars(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &l), Some([15, 13, 12]));
}

#[test]
fn bars_never_overrule_a_readable_cp() {
    let gd = embedded().unwrap();
    let l = lines("detail_scatterbug_wrong_name");
    let solve = |ivs| overpoke_core::detail::resolve_with(gd, &l, Some(ivs), None);
    for misread in [[15, 13, 10], [7, 7, 7]] {
        assert!(solve(misread).is_none(), "{misread:?}");
    }
    let s = solve([15, 13, 12]).unwrap();
    assert_eq!((s.species.id.as_str(), s.page.cp, s.candidates.len()), ("scatterbug", Some(205), 1));
}

/// Shadow Cubone caught from Rocket Leader Cliff: PURIFY button ⇒ shadow ⇒ ×1.2 stardust (961).
#[test]
fn shadow_cubone() {
    let l = lines("detail_shadow_cubone");
    let p = read_page(&l);
    assert!(p.shadow);
    assert_eq!(p.stardust_cost, Some(961));
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "cubone");
    assert!(s.shadow);
    assert!(!s.candidates.is_empty());
    let sc = read_page(&lines("detail_shadow_cubone_scrolled"));
    assert_eq!(sc.caught_how.as_deref(), Some("CAUGHT AFTER DEFEATING LEADER CLIFF"));
    assert_eq!(sc.caught_place.as_deref(), Some("Veselá, Zlínský kraj, Czechia"));
    assert_eq!(sc.caught_date.as_deref(), Some("25/11/2026"));
    assert_eq!(sc.moves, vec!["Rock Smash", "Frustration"]);
}

/// Nicknamed Sableye: OCR returned "CР661" (Cyrillic Р) and Sableye has no evolution family.
#[test]
fn sableye_cyrillic_cp_no_family() {
    let l = lines("detail_sableye_cyrillic");
    let s = resolve(embedded().unwrap(), &l).unwrap();
    assert_eq!(s.species.id, "sableye");
    assert_eq!(s.page.cp, Some(661));
    // Its old nickname says 13/13/15.
    assert!(s.candidates.iter().any(|c| c.iv == Ivs { atk: 13, def: 13, sta: 15 }), "{:?}", s.candidates);
}

/// Scrolled-down Sableye pages: no CP, but moves / catch caption / OverPoke name are still there.
#[test]
fn scrolled_sableye() {
    use overpoke_core::detail::read_scrolled;
    let g = embedded().unwrap();
    let bottom = read_scrolled(g, &lines("detail_scrolled_082927"), "sableye").unwrap();
    assert!(bottom.consistent);
    assert_eq!(bottom.moves, vec!["Shadow Claw", "Power Gem"]);
    assert_eq!(bottom.page.caught_place.as_deref(), Some("Veselá, Zlínský kraj, Czechia"));
    assert_eq!(bottom.page.caught_date.as_deref(), Some("17/07/2020"));
    let middle = read_scrolled(g, &lines("detail_scrolled_082930"), "sableye").unwrap();
    assert!(middle.consistent);
    assert_eq!(middle.named.map(|n| (n.oid, n.iv.atk, n.iv.def, n.iv.sta)), Some((3, 13, 13, 15)));
    // The same page must not be accepted as a different species.
    assert!(!read_scrolled(g, &lines("detail_scrolled_082927"), "machamp").unwrap().consistent);
}

/// Staryu scrolled so far that the candy row sits at the top of the screen.
#[test]
fn scrolled_staryu_candy_near_top() {
    use overpoke_core::detail::read_scrolled;
    let s = read_scrolled(embedded().unwrap(), &lines("detail_scrolled_staryu"), "staryu").unwrap();
    assert_eq!(s.page.candy.as_deref(), Some("STARYU"));
    assert!(s.consistent);
    assert_eq!(s.moves, vec!["Water Gun", "Bubble Beam"]);
}

/// Favourite ★ from pixels: real unfilled stars on sand (Groudon) and water (Staryu), and the
/// Groudon frame with a filled star drawn in.
#[test]
fn favourite_star() {
    use overpoke_core::appraisal::read_favorite;
    let dir = env!("CARGO_MANIFEST_DIR");
    let check = |file: &str, cp_line: &str| {
        let img = image::open(format!("{dir}/tests/fixtures/{file}.png")).unwrap().to_rgba8();
        let (w, h) = img.dimensions();
        read_favorite(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &parse_lines(cp_line))
    };
    assert_eq!(check("fav_no_groudon", "0.3385 0.0549 0.5975 0.0860\tCP2336\n"), Some(false));
    assert_eq!(check("fav_no_staryu", "0.3607 0.0541 0.5725 0.0860\tCP103\n"), Some(false));
    assert_eq!(check("fav_yes_groudon", "0.3385 0.0549 0.5975 0.0860\tCP2336\n"), Some(true));
    assert_eq!(check("fav_no_groudon", "0.1 0.9 0.3 0.95\tGROUDON CANDY\n"), None);
}

/// Gym badge tier from the frame colour (real pages, right half blacked out).
#[test]
fn gym_badge_tiers() {
    use overpoke_core::badges::gym_tier;
    let dir = env!("CARGO_MANIFEST_DIR");
    let centred = parse_lines("0.3119 0.5000 0.6752 0.5132\tTOTAL GYM ACTIVITY\n");
    let tier = |f: &str| {
        let img = image::open(format!("{dir}/tests/fixtures/gym_tier_{f}.png")).unwrap().to_rgba8();
        let (w, h) = img.dimensions();
        gym_tier(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &centred)
    };
    assert_eq!(tier("bronze"), Some(1));
    assert_eq!(tier("silver"), Some(2));
    assert_eq!(tier("gold"), Some(3));
    assert_eq!(tier("none"), Some(0));
}

/// Multi-select storage: the green-tinted (selected) cards on a real frame.
#[test]
fn storage_selection() {
    use overpoke_core::badges::grid_selection;
    let dir = env!("CARGO_MANIFEST_DIR");
    let img = image::open(format!("{dir}/tests/fixtures/storage_select.png")).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    let l = overpoke_core::detail::parse_lines(&std::fs::read_to_string(format!("{dir}/tests/fixtures/screen_storage_select.txt")).unwrap());
    let sel: Vec<u32> = grid_selection(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &l).into_iter().filter(|x| x.1).map(|x| x.0).collect();
    assert_eq!(sel, vec![214, 301, 103, 746, 500]);
}

/// Multi-select storage scrolled so the top row's CPs are under the search bar: those cards are
/// known by name, and their tint is read below the name. "TAG (27)" is a button, not the name of
/// the card above it (XX0BTEAFQ87, behind the buttons).
#[test]
fn storage_selection_name_only() {
    use overpoke_core::badges::grid_selection;
    let dir = env!("CARGO_MANIFEST_DIR");
    let img = image::open(format!("{dir}/tests/fixtures/storage_select_top.png")).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    let l = overpoke_core::detail::parse_lines(&std::fs::read_to_string(format!("{dir}/tests/fixtures/screen_storage_select_top.txt")).unwrap());
    let all = grid_selection(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &l);
    let named: Vec<(String, bool)> = all.iter().filter_map(|x| x.2.clone().map(|n| (n, x.1))).collect();
    assert_eq!(named, vec![("XXOBAECC284".into(), true), ("XXOBBFDBA87".into(), true), ("XXOBCBBE380".into(), false)]);
    let mut by_cp: Vec<u32> = all.iter().filter(|x| x.2.is_none() && x.1).map(|x| x.0).collect();
    by_cp.sort();
    assert_eq!(by_cp, vec![53, 503, 1947]);
    let cards = overpoke_core::screens::storage_grid(&l);
    assert!(cards.iter().any(|f| matches!(f, overpoke_core::screens::Fact::GridCard { cp: 419, name } if name == "XXOBTEAFQ87")));
}

/// Appraisal of a shiny XL Alolan Raichu: the professor hides the type row and the caption only
/// says "Raichu". With the page just seen as Alolan, the appraisal must resolve as Alolan too.
#[test]
fn appraisal_keeps_regional_form() {
    use overpoke_core::detail::resolve_prefer;
    let g = embedded().unwrap();
    let l = lines("detail_appraisal_alolan_raichu");
    assert_eq!(resolve(g, &l).unwrap().species.id, "raichu");
    let s = resolve_prefer(g, &l, None, Some("Raichu"), Some("raichu_alolan")).unwrap();
    assert_eq!(s.species.id, "raichu_alolan");
    // A wrong memory never beats visible types: the full page shows Electric/Psychic.
    let page = lines("detail_alolan_raichu_page");
    assert_eq!(resolve_prefer(g, &page, None, None, Some("raichu")).unwrap().species.id, "raichu_alolan");
}

/// Nidoran♀: OCR turns ♀ into "f", "P", "S"… ("Nidoran f", "NIDORAN P CANDY"); the data calls it
/// "Nidoran Female". Also "CPЗ44" with a Cyrillic З for 3.
#[test]
fn nidoran_female() {
    let g = embedded().unwrap();
    for f in ["detail_nidoran_female", "detail_nidoran_female_appraisal"] {
        let s = resolve(g, &lines(f)).unwrap_or_else(|| panic!("{f}"));
        assert_eq!(s.species.id, "nidoran_female", "{f}");
    }
    assert_eq!(g.species_by_name("Nidoran d")[0].id, "nidoran_male");
    // Unclear symbol: both stay possible.
    assert!(g.species_by_name("Nidoran +").len() >= 2);
}

/// Golbat's wings cover the CP: with HP and the appraisal bars the IVs are still exact.
#[test]
fn cp_covered_by_a_big_pokemon() {
    use overpoke_core::detail::resolve_with;
    let g = embedded().unwrap();
    let l = lines("detail_golbat_cp_covered");
    assert_eq!(read_page(&l).cp, None);
    // Species from the appraisal caption ("This Golbat was caught on…"), as the app does.
    let hint = overpoke_core::appraisal::read_caught(&l).map(|c| c.species);
    let s = resolve_with(g, &l, Some([13, 12, 14]), hint.as_deref()).unwrap();
    assert_eq!(s.species.id, "golbat");
    assert_eq!(s.candidates.len(), 1);
    assert_eq!(s.candidates[0].iv, Ivs { atk: 13, def: 12, sta: 14 });
    // Without CP and stardust the HP alone fits many levels, so even other bars can "fit": that's
    // why the app needs two identical bar reads before trusting bars when the CP is covered.
    // No CP, no bars and no stardust (the professor covers it): no answer at all, never a guess.
    assert!(resolve_with(g, &l, None, hint.as_deref()).is_none());
}

/// During an appraisal the tag chips are hidden: tags must not count as read (empty ≠ no tags).
#[test]
fn appraisal_hides_tags() {
    assert!(!read_page(&lines("appraisal_203359")).tags_read);
    assert!(read_page(&lines("detail_203351")).tags_read);
}

/// Vivillon pattern icons above the Evolve button (Scatterbugs named after their pattern; the
/// band around the buttons of a page with a tag row). Same pattern on two Scatterbugs is close,
/// different patterns are far apart, including the look-alike pairs.
#[test]
fn vivillon_patterns() {
    use overpoke_core::vivillon::{classify, difference, fingerprint, SAME_BELOW};
    let dir = env!("CARGO_MANIFEST_DIR");
    let fp_at = |file: &str, evolve: &str| {
        let img = image::open(format!("{dir}/tests/fixtures/vivillon_{file}.png")).unwrap().to_rgba8();
        let (w, h) = img.dimensions();
        fingerprint(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &parse_lines(evolve)).unwrap()
    };
    let fp = |file: &str, shift: f32| fp_at(file, &format!("{:.4} 0.6560 0.4130 0.7440\tEVOLVE\n", (182.0 + shift) / 720.0));
    let (sun, tundra, monsoon, ocean, tundra2) = (fp("sun", 0.0), fp("tundra", 0.0), fp("monsoon", 0.0), fp("ocean", 20.0), fp("tundra2", 0.0));
    assert!(difference(&tundra, &tundra2) < SAME_BELOW);
    for (a, b) in [(&sun, &ocean), (&tundra, &monsoon), (&sun, &tundra), (&monsoon, &ocean)] {
        assert!(difference(a, b) > 0.25, "{}", difference(a, b));
    }
    let learned = vec![(18, sun.to_vec()), (19, tundra.to_vec()), (11, monsoon.to_vec())];
    assert_eq!(classify(&tundra2, &learned), Some(19));
    // Ocean isn't learned: no pattern rather than the nearest one.
    assert_eq!(classify(&ocean, &learned), None);
    let elegant = fp_at("elegant", "0.2508 0.5949 0.4180 0.6970\tEVOLVE\n");
    let mut learned: Vec<_> = learned.into_iter().chain([(12, ocean.to_vec())]).collect();
    assert_eq!(classify(&elegant, &learned), None);
    learned.push((2, elegant.to_vec()));
    assert_eq!(classify(&elegant, &learned), Some(2));
    // No Evolve label, or no bubble where it should be: nothing.
    let img = image::open(format!("{dir}/tests/fixtures/vivillon_sun.png")).unwrap().to_rgba8();
    let (w, h) = img.dimensions();
    assert!(fingerprint(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &parse_lines("0.2 0.1 0.4 0.2\tPOWER UP\n")).is_none());
    assert!(fingerprint(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &parse_lines("0.2528 0.2000 0.4130 0.2880\tEVOLVE\n")).is_none());
}

#[test]
fn qq_nicknames_exeggutor_and_flabebe() {
    let gd = embedded().unwrap();
    // Alolan Exeggutor: the neck hides a CP digit ("CP257" for 2547); candy + types still tell it.
    let l = lines("detail_qq_095143");
    let s = resolve(gd, &l).expect("exeggutor");
    assert_eq!(s.species.id, "exeggutor_alolan");
    // Flabébé: the candy has accents.
    let l = lines("detail_qq_095203");
    let p = read_page(&l);
    eprintln!("{:?} {:?} {:?} {:?}", p.candy, p.cp, p.hp_max, p.stardust_cost);
    let s = resolve(gd, &l).expect("flabebe");
    assert_eq!(s.species.id, "flabebe");
}
