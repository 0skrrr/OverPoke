//! Readers for the tracker screens (storage/bag/egg counters, tags, friends, gifts, items, eggs,
//! trainer profile). Each turns OCR lines into small typed facts that the app stores.
//! Layout facts come from docs/design/screen-catalogue.md (real screenshots).

use crate::detail::Line;

#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    /// A `value/max` (or plain) number shown on screen: storage, bag, eggs, friends, search results.
    Counter { key: String, value: u32, max: Option<u32> },
    /// "N Pokémon have this tag."
    TagCount { tag: String, count: u32 },
    /// One row of the friends list.
    Friend { name: String, nickname: Option<String>, status: Option<String>, gift_waiting: bool },
    /// A friend's profile page. `gift_sent` when the "Gift sent!" toast is visible.
    FriendProfile { name: String, nickname: Option<String>, level: Option<u32>, xp: Option<u64>, gift_sent: bool },
    /// Opening a gift: postcard from `sender`.
    GiftOpened { sender: String, stop: String, place: Option<String> },
    Item { name: String, count: u32 },
    Egg { walked: f32, km: u32 },
    EggDetail { walked: f32, km: u32, received_place: Option<String>, received_date: Option<String> },
    /// Profile totals ("Pokémon Caught" → "7,562").
    TrainerStat { key: String, value: String },
    /// One card in the Pokémon storage grid: CP and the name shown (species or nickname).
    GridCard { cp: u32, name: String },
    /// Weather screen: condition and the types it boosts.
    Weather { condition: String, boosted: Vec<String> },
    /// Storage filtered by a search (typed, or a tag tapped on the Tags tab) and how many
    /// Pokémon match. A tag search starts with `#` (a tag tapped on the Tags tab gets one too);
    /// without it the text is one of the game's own keywords ("legendary" ≠ the tag "#Legendary").
    StorageSearch { query: String, results: u32 },
    /// Tag names in the order the game lists them (the user's own order), top to bottom, as far
    /// as they are visible. Neighbours in this list are really neighbours. `sheet`: from the
    /// "TAG 1 POKÉMON" sheet, which shows the whole list at once (the Tags tab shows ~4).
    TagList { tags: Vec<String>, sheet: bool },
}

fn up(s: &str) -> String {
    s.to_uppercase()
}

fn num(s: &str) -> Option<u64> {
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    d.parse().ok()
}

/// "1551/1600" → (1551, 1600)
fn fraction(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.split_once('/')?;
    Some((num(a)? as u32, num(b)? as u32))
}

/// Line directly below `l` in roughly the same column.
fn below<'a>(lines: &'a [Line], l: &Line, max_gap: f32) -> Option<&'a Line> {
    lines
        .iter()
        .filter(|o| o.t >= l.b - 0.005 && o.t - l.b < max_gap && (o.cx() - l.cx()).abs() < 0.12 && !std::ptr::eq(*o, l))
        .min_by(|a, b| a.t.total_cmp(&b.t))
}

/// Value on the same row, to the right of `l`.
fn right_of<'a>(lines: &'a [Line], l: &Line) -> Option<&'a Line> {
    lines
        .iter()
        .filter(|o| o.l > l.r && (o.cy() - l.cy()).abs() < 0.012)
        .min_by(|a, b| a.l.total_cmp(&b.l))
}

/// Header counters (top of storage, bag, friends screens) and "Bonus Storage".
pub fn counters(lines: &[Line]) -> Vec<Fact> {
    let mut out = Vec::new();
    for l in lines.iter().filter(|l| l.t < 0.12 || up(&l.text) == "BONUS STORAGE") {
        let key = match up(&l.text).replace('É', "E").as_str() {
            "ITEMS" => "bag",
            "POKEMON" => "storage",
            "EGGS" => "eggs",
            "FRIENDS" => "friends",
            "BONUS STORAGE" => "egg_bonus",
            _ => continue,
        };
        let Some(v) = below(lines, l, 0.05) else { continue };
        if let Some((a, b)) = fraction(&v.text) {
            out.push(Fact::Counter { key: key.into(), value: a, max: Some(b) });
        } else if v.text.contains('(') && key == "storage" {
            // Search results: "POKÉMON 🔍(112)"
            if let Some(n) = num(&v.text) {
                out.push(Fact::Counter { key: "search_results".into(), value: n as u32, max: None });
            }
        } else if let Some(n) = num(&v.text) {
            if key == "friends" {
                out.push(Fact::Counter { key: key.into(), value: n as u32, max: None });
            }
        }
    }
    out
}

pub fn tags(lines: &[Line]) -> Vec<Fact> {
    let mut out: Vec<Fact> = lines
        .iter()
        .filter(|l| l.text.contains("have this tag"))
        .filter_map(|l| {
            let count = num(l.text.split_whitespace().next()?)? as u32;
            let name = lines.iter().filter(|o| o.b <= l.t + 0.005 && l.t - o.b < 0.04 && (o.l - l.l).abs() < 0.05).max_by(|a, b| a.b.total_cmp(&b.b))?;
            Some(Fact::TagCount { tag: name.text.trim().to_string(), count })
        })
        .collect();
    let order: Vec<String> = out.iter().filter_map(|f| if let Fact::TagCount { tag, .. } = f { Some(tag.clone()) } else { None }).collect();
    if !order.is_empty() {
        out.push(Fact::TagList { tags: order, sheet: false });
    }
    out
}

/// The "TAG 1 POKÉMON" sheet: every tag as a row (dot + name), DONE at the bottom.
pub fn tag_assign(lines: &[Line]) -> Vec<Fact> {
    let Some(head) = lines.iter().find(|l| l.t < 0.15 && up(&l.text).starts_with("TAG ") && up(&l.text).contains("POK")) else { return vec![] };
    let done = lines.iter().find(|l| up(&l.text).trim() == "DONE").map(|l| l.t).unwrap_or(1.0);
    let mut rows: Vec<&Line> = lines.iter().filter(|l| l.t > head.b + 0.05 && l.b < done && l.l < 0.3 && l.cx() < 0.6).collect();
    rows.sort_by(|a, b| a.t.total_cmp(&b.t));
    let tags: Vec<String> = rows
        .iter()
        .map(|l| l.text.trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if tags.is_empty() { vec![] } else { vec![Fact::TagList { tags, sheet: true }] }
}

/// Which search the storage grid is filtered by, if any. Two layouts:
/// - a tag tapped on the Tags tab: the header shows the tag name with the match count below;
/// - a typed search: header "POKÉMON (112)", the text in the search bar below it.
pub fn storage_search(lines: &[Line]) -> Option<Fact> {
    let centred = |l: &&Line| l.cx() > 0.35 && l.cx() < 0.65;
    let header = lines.iter().filter(|l| l.t < 0.075).filter(centred).min_by(|a, b| a.t.total_cmp(&b.t))?;
    let h = up(&header.text).replace('É', "E");
    let count = below(lines, header, 0.04)?;
    if h.trim() == "POKEMON" {
        if !count.text.contains('(') {
            return None;
        }
        let results = num(&count.text)? as u32;
        let bar = lines.iter().filter(|l| l.t > 0.1 && l.t < 0.19).filter(centred).min_by(|a, b| a.t.total_cmp(&b.t))?;
        let q = bar.text.trim().trim_start_matches(['Q', 'q', '🔍']).trim();
        if q.is_empty() || up(q) == "SEARCH" {
            return None;
        }
        return Some(Fact::StorageSearch { query: q.to_string(), results });
    }
    if ["ITEMS", "EGGS", "FRIENDS", "TAGS"].contains(&h.trim()) || !count.text.trim().chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let results = num(&count.text)? as u32;
    Some(Fact::StorageSearch { query: format!("#{}", header.text.trim().trim_start_matches('#').trim()), results })
}

fn is_date_like(s: &str) -> bool {
    let d = s.chars().filter(|c| c.is_ascii_digit()).count();
    d >= 6 && s.trim().len() <= 12
}

pub fn friends_list(lines: &[Line]) -> Vec<Fact> {
    let mut out = Vec::new();
    // Trainer names sit in the name column (x ≈ 0.28) with the friend nickname right below.
    for l in lines.iter().filter(|l| (0.25..0.33).contains(&l.l) && l.t > 0.22) {
        let t = l.text.trim();
        if t.contains(' ') || t.contains("sent you") || t.contains("caught") {
            continue;
        }
        // Skip lines that are themselves the nickname of the row above.
        if lines.iter().any(|o| (0.25..0.33).contains(&o.l) && o.b <= l.t + 0.003 && l.t - o.b < 0.012) {
            continue;
        }
        let nickname = below(lines, l, 0.015).filter(|n| (0.25..0.33).contains(&n.l)).map(|n| n.text.trim().to_string());
        let status = lines.iter().find(|o| o.l > 0.65 && (o.cy() - l.cy()).abs() < 0.03 && o.t > l.t - 0.01).map(|o| o.text.trim().to_string());
        let gift_waiting = lines.iter().any(|o| o.text.starts_with(t) && o.text.contains("sent you a Gift") && o.t > l.t && o.t - l.t < 0.1);
        out.push(Fact::Friend { name: t.to_string(), nickname, status, gift_waiting });
    }
    out
}

fn strip_quotes(s: &str) -> Option<String> {
    let t = s.trim();
    let quoted = t.ends_with(['"', '”', '“']) || t.starts_with(['"', '“', '„']);
    if !quoted {
        return None;
    }
    let mut t = t.trim_matches(['"', '“', '”', '„']).to_string();
    // OCR often reads the opening quote as I / l / |.
    if s.trim().ends_with(['"', '”']) && !s.trim().starts_with(['"', '“', '„']) && t.len() > 1 {
        if let Some(rest) = t.strip_prefix(['I', 'l', '|']) {
            t = rest.to_string();
        }
    }
    Some(t)
}

/// The ME / FRIENDS / SOCIAL tab bar only exists on the user's own profile and the friends list.
fn has_profile_tabs(lines: &[Line]) -> bool {
    let tab = |t: &str| lines.iter().any(|l| l.t < 0.08 && up(&l.text).trim() == t);
    tab("ME") && tab("SOCIAL")
}

pub fn friend_profile(lines: &[Line]) -> Vec<Fact> {
    // The user's own profile looks similar but has the tab bar: never save it as a friend.
    if has_profile_tabs(lines) {
        return vec![];
    }
    let top: Vec<&Line> = {
        let mut v: Vec<&Line> = lines.iter().filter(|l| l.t > 0.04 && l.t < 0.2 && l.l < 0.2).collect();
        v.sort_by(|a, b| a.t.total_cmp(&b.t));
        v
    };
    let Some(name) = top.first() else { return vec![] };
    let nickname = top.get(1).and_then(|l| strip_quotes(&l.text));
    let level = lines.iter().find_map(|l| up(&l.text).strip_prefix("LEVEL ").and_then(num)).map(|v| v as u32);
    let xp = lines.iter().find(|l| up(&l.text).ends_with(" XP")).and_then(|l| num(&l.text));
    let gift_sent = lines.iter().any(|l| l.text.contains("Gift sent"));
    let mut out = vec![Fact::FriendProfile { name: name.text.trim().to_string(), nickname, level, xp, gift_sent }];
    for key in ["Battles Won", "Distance Walked", "Pokémon Caught"] {
        if let Some(v) = lines.iter().find(|l| l.text.trim() == key).and_then(|l| right_of(lines, l)) {
            out.push(Fact::TrainerStat { key: format!("friend:{}:{key}", name.text.trim()), value: v.text.trim().to_string() });
        }
    }
    out
}

pub fn gift_open(lines: &[Line]) -> Vec<Fact> {
    if !lines.iter().any(|l| up(l.text.trim()) == "OPEN") {
        return vec![];
    }
    let Some(g) = lines.iter().find(|l| l.text.contains("Greetings from")) else { return vec![] };
    let mut card: Vec<&Line> = lines.iter().filter(|l| l.t > g.t && l.t < g.t + 0.2).collect();
    card.sort_by(|a, b| a.t.total_cmp(&b.t));
    // The sender is right-aligned at the bottom of the postcard.
    let Some(sender_idx) = card.iter().position(|l| l.l > 0.6) else { return vec![] };
    let body = &card[..sender_idx];
    let split = body.iter().position(|l| l.text.contains(',')).unwrap_or(body.len());
    let stop = body[..split].iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ");
    let place = (split < body.len()).then(|| body[split..].iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" "));
    vec![Fact::GiftOpened { sender: card[sender_idx].text.trim().to_string(), stop, place }]
}

/// Item names as shown in the bag (English UI).
const ITEMS: &[&str] = &[
    "Poké Ball", "Great Ball", "Ultra Ball", "Master Ball", "Potion", "Super Potion", "Hyper Potion", "Max Potion",
    "Revive", "Max Revive", "Razz Berry", "Nanab Berry", "Pinap Berry", "Golden Razz Berry", "Silver Pinap Berry",
    "Gift", "Incense", "Star Piece", "Lucky Egg", "Rare Candy", "Rare Candy XL", "Rocket Radar", "Super Rocket Radar",
    "Purified Gem", "Poffin", "Raid Pass", "Premium Battle Pass", "Remote Raid Pass", "Lure Module",
    "Glacial Lure Module", "Mossy Lure Module", "Magnetic Lure Module", "Rainy Lure Module", "Golden Lure Module",
    "Fast TM", "Charged TM", "Elite Fast TM", "Elite Charged TM", "Sun Stone", "King's Rock", "Metal Coat",
    "Dragon Scale", "Upgrade", "Sinnoh Stone", "Unova Stone", "Gimmighoul Coins", "Link Holder", "Max Particle",
];

pub fn items(lines: &[Line]) -> Vec<Fact> {
    let names: Vec<(&Line, &str)> = lines
        .iter()
        .filter_map(|l| ITEMS.iter().find(|n| n.eq_ignore_ascii_case(l.text.trim())).map(|n| (l, *n)))
        .collect();
    let mut out = Vec::new();
    for c in lines.iter().filter(|l| l.l < 0.2) {
        let t = c.text.trim();
        // Counts look like "x32" (OCR may read the x as × or Cyrillic х).
        let Some(rest) = t.strip_prefix(['x', '×', 'х', 'X']) else { continue };
        let Some(count) = num(rest).filter(|_| rest.trim().chars().all(|ch| ch.is_ascii_digit() || ch == ',')) else { continue };
        // The count sits under the item icon; the item's name is the nearest name above it.
        if let Some((_, name)) = names.iter().filter(|(n, _)| n.t < c.t && c.t - n.t < 0.12).max_by(|a, b| a.0.t.total_cmp(&b.0.t)) {
            out.push(Fact::Item { name: name.to_string(), count: count as u32 });
        }
    }
    out
}

fn km(s: &str) -> Option<(f32, u32)> {
    let t = s.trim().strip_suffix("km")?.trim();
    let (a, b) = t.split_once('/')?;
    Some((a.trim().replace(',', ".").parse().ok()?, b.trim().parse().ok()?))
}

pub fn eggs(lines: &[Line]) -> Vec<Fact> {
    lines.iter().filter_map(|l| km(&l.text)).map(|(walked, km)| Fact::Egg { walked, km }).collect()
}

pub fn egg_detail(lines: &[Line]) -> Vec<Fact> {
    let Some((walked, kmv)) = lines.iter().find_map(|l| km(&l.text)) else { return vec![] };
    let mut received_place = None;
    let mut received_date = None;
    if let Some(r) = lines.iter().find(|l| up(l.text.trim()) == "RECEIVED") {
        let mut after: Vec<&Line> = lines.iter().filter(|l| l.t > r.t && l.t < r.t + 0.15 && (l.l - r.l).abs() < 0.05).collect();
        after.sort_by(|a, b| a.t.total_cmp(&b.t));
        let date_idx = after.iter().position(|l| is_date_like(&l.text));
        received_date = date_idx.map(|i| after[i].text.trim().to_string());
        let end = date_idx.unwrap_or(after.len());
        let place = after[..end].iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ");
        received_place = (!place.is_empty()).then_some(place);
    }
    vec![Fact::EggDetail { walked, km: kmv, received_place, received_date }]
}

pub fn profile_me(lines: &[Line]) -> Vec<Fact> {
    let mut out = Vec::new();
    // The trainer name, just below the tab bar (so the app can tell the user apart from friends).
    if has_profile_tabs(lines) {
        let name = lines.iter().filter(|l| l.t > 0.1 && l.t < 0.2 && l.l < 0.2).min_by(|a, b| a.t.total_cmp(&b.t));
        if let Some(n) = name.filter(|n| n.text.trim().chars().all(|c| c.is_ascii_alphanumeric()) && n.text.trim().len() >= 3) {
            out.push(Fact::TrainerStat { key: "name".into(), value: n.text.trim().to_string() });
        }
    }
    for (label, key) in [
        ("Distance Walked", "distance"),
        ("Pokémon Caught", "caught"),
        ("PokéStops Visited", "pokestops"),
        ("Total XP", "total_xp"),
        ("Start Date", "start_date"),
    ] {
        if let Some(v) = lines.iter().find(|l| l.text.trim().trim_end_matches(':') == label).and_then(|l| right_of(lines, l)) {
            out.push(Fact::TrainerStat { key: key.into(), value: v.text.trim().to_string() });
        }
    }
    if let Some(l) = lines.iter().find(|l| l.text.starts_with("You walked")) {
        out.push(Fact::TrainerStat { key: "week_km".into(), value: l.text.trim_start_matches("You walked").trim().to_string() });
    }
    out
}

pub fn weather(lines: &[Line]) -> Vec<Fact> {
    let Some(h) = lines.iter().find(|l| up(&l.text).contains("BOOSTED TYPES")) else { return vec![] };
    let boosted: Vec<String> = lines
        .iter()
        .filter(|l| l.t > h.b && l.t < h.b + 0.15)
        .filter_map(|l| crate::types::by_name(l.text.trim()).map(|t| crate::types::name(t).to_string()))
        .collect();
    // Condition: the large centred line above the BOOSTED TYPES header.
    let condition = lines
        .iter()
        .filter(|l| l.b < h.t && l.t > 0.3 && (l.cx() - 0.5).abs() < 0.15 && !l.text.contains("Gadget"))
        .max_by(|a, b| a.b.total_cmp(&b.b))
        .map(|l| l.text.trim().to_string())
        .unwrap_or_default();
    vec![Fact::Weather { condition, boosted }]
}

/// Storage grid cards: "CP 535" with the name about one card-row-third below it.
pub fn storage_grid(lines: &[Line]) -> Vec<Fact> {
    let mut out = Vec::new();
    for c in lines.iter().filter(|l| l.t > 0.17) {
        let compact: String = c.text.to_uppercase().chars().filter(|ch| !ch.is_whitespace()).collect();
        let Some(rest) = compact.strip_prefix("CP") else { continue };
        let Ok(cp) = rest.parse::<u32>() else { continue };
        if !(10..=10000).contains(&cp) {
            continue;
        }
        let name = lines
            .iter()
            .filter(|n| n.t > c.b && n.t < c.b + 0.12 && (n.cx() - c.cx()).abs() < 0.1 && n.b < 0.985)
            .min_by(|a, b| a.t.total_cmp(&b.t));
        if let Some(n) = name {
            let t = n.text.trim().trim_start_matches(|ch: char| !ch.is_alphanumeric()).trim().to_string();
            if !t.is_empty() && !t.to_uppercase().starts_with("CP") {
                out.push(Fact::GridCard { cp, name: t });
            }
        }
    }
    out
}

/// All facts for a screen label (from the classifier).
pub fn read(label: &str, lines: &[Line]) -> Vec<Fact> {
    let mut out = counters(lines);
    out.extend(match label {
        "tags" => tags(lines),
        "friends_list" => friends_list(lines),
        "friend_profile" => friend_profile(lines),
        "gift_open" => gift_open(lines),
        "items" => items(lines),
        "eggs" => eggs(lines),
        "egg_detail" => egg_detail(lines),
        "profile_me" => profile_me(lines),
        "weather" => weather(lines),
        "tag_assign" => tag_assign(lines),
        "storage_grid" | "storage_search" => {
            let mut v = storage_grid(lines);
            v.extend(storage_search(lines));
            v
        }
        _ => vec![],
    });
    out
}
