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
    TagList { tags: Vec<String>, sheet: bool, end: bool },
    /// "Are you sure you want to delete the testDelete tag?"
    TagDeleteConfirm { tag: String },
    /// A gym badge page. Numbers drawn in faint grey (zeros) aren't read: `None` = not seen.
    /// `defending`: the "TIME DEFENDING" timer when one of the user's Pokémon is in that gym.
    GymBadge { name: String, victories: Option<u32>, time_defended: Option<String>, treats: Option<u32>, defending: Option<String> },
    /// A name in the gym badge grid; long names end in "..." (`truncated`).
    GymName { name: String, truncated: bool },
    /// Buddy History page (either scroll half). `species` is the name the game shows, upper case.
    /// A medal page: name, current progress (km medals have decimals) and the next goal. `goal`
    /// is `None` when the medal is complete (only the number is shown).
    Medal { name: String, progress: f64, goal: Option<u32> },
    /// "Do you want to transfer 8 Pokémon to the professor?" (`count`), or one Pokémon by name.
    TransferConfirm { count: Option<u32>, name: Option<String> },
    /// Storage in multi-select mode ("SELECT ALL"), with the number on "TRANSFER (7)".
    SelectMode { selected: Option<u32> },
    /// Today tab → "Pokémon in Gyms": each defender's nickname (when readable) and time
    /// defending (days:hours:minutes:seconds). `complete` when the whole list is on screen.
    GymDefenders { defenders: Vec<(Option<String>, String)>, complete: bool },
    /// A saved battle party on the Battle → Party tab: its league section (`None` when the league
    /// header scrolled off), name and its 3 Pokémon as (CP, name on the card).
    BattleParty { league: Option<String>, name: String, members: Vec<(u32, Option<String>)> },
    BuddyHistory {
        species: String,
        days: Option<u32>,
        last_together: Option<String>,
        caught_date: Option<String>,
        caught_place: Option<String>,
        activities: Vec<(String, String)>,
    },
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
        // "TIPS / LEARN MORE" below the last tag: the end of the list is on screen.
        let last_b = lines.iter().filter(|l| l.text.contains("have this tag")).map(|l| l.b).fold(0.0f32, f32::max);
        let end = lines.iter().any(|l| l.t > last_b && matches!(up(&l.text).trim(), "TIPS" | "LEARN MORE"));
        out.push(Fact::TagList { tags: order, sheet: false, end });
    }
    out
}

/// The "TAG 1 POKÉMON" sheet: every tag as a row (dot + name), DONE at the bottom.
pub fn tag_assign(lines: &[Line]) -> Vec<Fact> {
    let Some(head) = lines.iter().find(|l| l.t < 0.15 && up(&l.text).starts_with("TAG ") && up(&l.text).contains("POK")) else { return vec![] };
    let done = lines.iter().find(|l| up(&l.text).trim() == "DONE").map(|l| l.t).unwrap_or(1.0);
    let mut rows: Vec<&Line> = lines.iter().filter(|l| l.t > head.b + 0.05 && l.b < done && l.l < 0.3 && l.cx() < 0.6).collect();
    rows.sort_by(|a, b| a.t.total_cmp(&b.t));
    // "+ Add New Tag" closes the list: it's the end marker, not a tag.
    let is_add = |t: &str| up(t).replace(' ', "").contains("ADDNEWTAG");
    let end = rows.iter().any(|l| is_add(&l.text));
    let tags: Vec<String> = rows
        .iter()
        .filter(|l| !is_add(&l.text))
        .map(|l| l.text.trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if tags.is_empty() { vec![] } else { vec![Fact::TagList { tags, sheet: true, end }] }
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
        // The search box: centred when empty, "< Q lucario" from the left edge when typed in.
        let bar = lines
            .iter()
            .filter(|l| l.t > 0.1 && l.t < 0.19 && !up(&l.text).contains("EVOLUTIONARY"))
            .filter(|l| centred(l) || l.text.trim_start().starts_with(['<', 'Q', 'q', '🔍']))
            .min_by(|a, b| a.t.total_cmp(&b.t))?;
        let q = bar.text.trim().trim_start_matches(['<', ' ']).trim_start_matches(['Q', 'q', '🔍']).trim();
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

/// A friend's page at rest: "TOTAL ACTIVITY" (or, when scrolled up, "FRIENDSHIP LEVEL") sits where
/// it does on a still page. While swiping between friends two pages are half visible and their
/// numbers would mix.
fn friend_page_at_rest(lines: &[Line]) -> bool {
    if let Some(t) = lines.iter().find(|l| up(&l.text).replace(' ', "") == "TOTALACTIVITY") {
        return (t.cx() - 0.5).abs() < 0.03;
    }
    lines.iter().find(|l| up(&l.text).replace(' ', "").contains("FRIENDSHIPLEVEL")).is_some_and(|f| (f.l - 0.405).abs() < 0.03)
}

pub fn friend_profile(lines: &[Line]) -> Vec<Fact> {
    // The user's own profile looks similar but has the tab bar: never save it as a friend.
    if has_profile_tabs(lines) || !friend_page_at_rest(lines) {
        return vec![];
    }
    let top: Vec<&Line> = {
        let mut v: Vec<&Line> = lines.iter().filter(|l| l.t > 0.04 && l.t < 0.2 && l.l < 0.2).collect();
        v.sort_by(|a, b| a.t.total_cmp(&b.t));
        v
    };
    // Scrolled a little: the name is off-screen and the buddy line ("& Raichu") is the top line.
    let Some(name) = top.first().filter(|n| !n.text.trim_start().starts_with('&')) else { return vec![] };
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

/// A friend's profile: friendship level, SEND GIFT / TRADE, REMOVE FRIEND. The user's own has none.
fn is_friend_page(lines: &[Line]) -> bool {
    let has = |t: &str| lines.iter().any(|l| up(&l.text).replace(' ', "").contains(t));
    has("FRIENDSHIPLEVEL") || has("REMOVEFRIEND") || (has("SENDGIFT") && has("TRADE"))
}

pub fn profile_me(lines: &[Line]) -> Vec<Fact> {
    let mut out = Vec::new();
    // A friend's page has the same "Distance Walked" / "Pokémon Caught" rows: never take those
    // as the user's own. Only the user's profile has the ME / FRIENDS / SOCIAL tabs.
    if !has_profile_tabs(lines) || is_friend_page(lines) {
        return out;
    }
    // The trainer name, just below the tab bar (so the app can tell the user apart from friends).
    {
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
        // "CP 1540", also as misread by ML Kit: "ce 1540", "CR1540".
        let Some(rest) = compact.strip_prefix("CP").or_else(|| {
            let mut ch = compact.chars();
            (ch.next() == Some('C') && ch.next().is_some_and(|x| "ERF".contains(x))).then(|| &compact[2..])
        }) else { continue };
        let Ok(cp) = rest.parse::<u32>() else { continue };
        if !(10..=10000).contains(&cp) {
            continue;
        }
        // The name line below: in this card's column, or a wide line running across it (ML Kit
        // merges the names of neighbouring cards: "XX0OR688P49 XX0OD13CM36 XX00CE87Y64").
        let name = lines
            .iter()
            .filter(|n| n.t > c.b && n.t < c.b + 0.12 && n.b < 0.985 && !is_select_button(&n.text) && ((n.cx() - c.cx()).abs() < 0.1 || (n.r - n.l > 0.45 && n.l - 0.02 <= c.cx() && c.cx() <= n.r + 0.02)))
            .min_by(|a, b| a.t.total_cmp(&b.t));
        if let Some(n) = name {
            let words: Vec<&str> = n.text.split_whitespace().collect();
            let text = if n.r - n.l > 0.45 && words.len() >= 2 {
                // One word per column, in screen order: take the one in this card's column.
                let k = words.len() as f32;
                let i = (((c.cx() - n.l) / (n.r - n.l)) * k).floor().clamp(0.0, k - 1.0) as usize;
                words[i].to_string()
            } else {
                n.text.clone()
            };
            let t = text.trim().trim_start_matches(|ch: char| !ch.is_alphanumeric()).trim().to_string();
            if !t.is_empty() && !t.to_uppercase().starts_with("CP") {
                out.push(Fact::GridCard { cp, name: t });
            }
        }
    }
    // A card whose CP has scrolled off the top still shows its name: an OverPoke name alone says
    // which Pokémon it is (CP 0 = not visible).
    for w in name_only_cards(lines, &out) {
        out.push(Fact::GridCard { cp: 0, name: w.0 });
    }
    out
}

/// The "TAG (27)" / "TRANSFER (27)" buttons over the grid in multi-select mode: never a card's name.
pub fn is_select_button(text: &str) -> bool {
    let t = up(text).replace(' ', "");
    t.starts_with("TAG(") || t.starts_with("TRANSFER(")
}

/// A whole OverPoke name, or one OCR misread (5 as S, 2 as Z…): the doubled purpose letter and
/// the full length. The app only accepts a misread one when it has the shape of exactly one
/// saved name, so a stray word never becomes a card.
fn looks_like_overpoke_name(w: &str) -> bool {
    if crate::naming::parse(w).is_some() {
        return true;
    }
    let c: Vec<char> = w.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    (10..=12).contains(&c.len()) && c[0] == c[1] && crate::naming::Purpose::from_letter(c[0]).is_some()
}

/// OverPoke names on the grid with no card CP read for them: (name, its line).
pub fn name_only_cards<'a>(lines: &'a [Line], cards: &[Fact]) -> Vec<(String, &'a Line)> {
    let used: Vec<String> = cards.iter().filter_map(|f| if let Fact::GridCard { name, .. } = f { Some(name.to_uppercase()) } else { None }).collect();
    let mut out: Vec<(String, &Line)> = Vec::new();
    for l in lines.iter().filter(|l| l.t > 0.17 && l.b < 0.985) {
        for w in l.text.split_whitespace() {
            let w = w.trim_matches(|ch: char| !ch.is_alphanumeric());
            if w.len() < 9 || !looks_like_overpoke_name(w) || used.contains(&w.to_uppercase()) || out.iter().any(|(n, _)| n.eq_ignore_ascii_case(w)) {
                continue;
            }
            out.push((w.to_string(), l));
        }
    }
    out
}

/// The page is at rest (not mid-swipe between badges): its title and the "TOTAL GYM ACTIVITY"
/// heading are centred.
fn gym_page_centred(lines: &[Line]) -> bool {
    // Compared without spaces: ML Kit reads "TOTALGYM ACTIVITY" now and then.
    lines.iter().any(|l| up(&l.text).replace(' ', "").contains("TOTALGYMACTIVITY") && (l.cx() - 0.5).abs() < 0.04)
}

/// Value under a small caps label ("VICTORIES" → "26").
fn value_under(lines: &[Line], label: &str) -> Option<String> {
    let l = lines.iter().find(|l| up(&l.text).trim() == label)?;
    lines
        .iter()
        .filter(|o| o.t > l.b - 0.003 && o.t - l.b < 0.03 && (o.cx() - l.cx()).abs() < 0.1)
        .min_by(|a, b| a.t.total_cmp(&b.t))
        .map(|o| o.text.trim().to_string())
}

/// Gym badge page: the name (centred at the top, may wrap onto two lines) and the activity
/// numbers. Skipped while swiping between badges.
pub fn gym_detail(lines: &[Line]) -> Vec<Fact> {
    if !gym_page_centred(lines) {
        return vec![];
    }
    let mut top: Vec<&Line> = lines.iter().filter(|l| l.t < 0.11 && (l.cx() - 0.5).abs() < 0.08).collect();
    top.sort_by(|a, b| a.t.total_cmp(&b.t));
    let name = top.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ");
    if name.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        return vec![];
    }
    let n = |label: &str| value_under(lines, label).and_then(|v| num(&v)).map(|v| v as u32);
    let defending = lines
        .iter()
        .find(|l| up(&l.text).trim() == "TIME DEFENDING")
        .and_then(|l| below(lines, l, 0.03))
        .map(|v| v.text.trim().to_string());
    vec![Fact::GymBadge {
        name,
        victories: n("VICTORIES"),
        // "Om Os" = "0m 0s": a letter O before a time unit is a zero.
        time_defended: value_under(lines, "TIME DEFENDED")
            .map(|v| v.split_whitespace().map(|w| if w.len() >= 2 && w.starts_with(['O', 'o']) && w[1..].chars().all(|c| "dhms".contains(c)) { format!("0{}", &w[1..]) } else { w.to_string() }).collect::<Vec<_>>().join(" "))
            .filter(|v| v.chars().any(|c| c.is_ascii_digit())),
        treats: n("TREATS"),
        defending,
    }]
}

/// Gym badge grid: each card's name is one or two short lines under the badge.
pub fn gym_badges(lines: &[Line]) -> Vec<Fact> {
    let mut cells: Vec<&Line> = lines
        .iter()
        .filter(|l| l.t > 0.1 && l.b < 0.995 && up(&l.text).trim() != "GYM BADGES" && l.text.chars().any(|c| c.is_alphabetic()))
        .collect();
    cells.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut used = vec![false; cells.len()];
    let mut out = Vec::new();
    for i in 0..cells.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut text = cells[i].text.trim().to_string();
        let mut last = cells[i];
        // A second line directly below, in the same column.
        if let Some(j) = (i + 1..cells.len()).find(|&j| !used[j] && (cells[j].cx() - last.cx()).abs() < 0.06 && cells[j].t > last.t && cells[j].t - last.b < 0.012) {
            used[j] = true;
            text = format!("{text} {}", cells[j].text.trim());
            last = cells[j];
        }
        // The bottom row is often cut off by the screen edge: only keep complete cards.
        if last.b > 0.97 {
            continue;
        }
        // "..." is read as "...", "..", "." or "…" depending on the OCR.
        let truncated = text.ends_with('.') || text.ends_with('…');
        let name = text.trim_end_matches(['.', '…']).trim().to_string();
        if name.len() >= 2 {
            out.push(Fact::GymName { name, truncated });
        }
    }
    out
}

/// Buddy History (one buddy). The upper half has days together / caught; the lower half the
/// activity counts. Both name the species ("ACTIVITIES WITH THIS VOLCANION", "VOLCANION CANDY").
pub fn buddy_history(lines: &[Line]) -> Vec<Fact> {
    let species = lines
        .iter()
        .find_map(|l| up(&l.text).split_once("ACTIVITIES WITH THIS ").map(|(_, s)| s.trim().to_string()))
        .or_else(|| {
            lines
                .iter()
                .find(|l| up(&l.text).trim() == "CANDY")
                .and_then(|c| {
                    lines
                        .iter()
                        .filter(|o| !std::ptr::eq(*o, c) && o.t < c.t && o.b <= c.t + 0.01 && c.t - o.b < 0.02 && (o.l - c.l).abs() < 0.03)
                        .max_by(|a, b| a.b.total_cmp(&b.b))
                })
                .map(|l| up(&l.text).trim().to_string())
        });
    // Only a real Pokémon name (never "CANDY", "CANDIES"…).
    let real = |s: &String| crate::gamedata::embedded().is_some_and(|g| !g.species_by_name(s).is_empty());
    let Some(species) = species.filter(real) else { return vec![] };
    let days = lines
        .iter()
        .find(|l| up(&l.text).contains("TOTAL DAYS SPENT"))
        .and_then(|t| lines.iter().filter(|o| o.b <= t.t + 0.005 && t.t - o.b < 0.04).max_by(|a, b| a.b.total_cmp(&b.b)))
        .and_then(|l| l.text.split_whitespace().next().and_then(num))
        .map(|v| v as u32);
    let last_together = lines.iter().find_map(|l| l.text.split_once("together:").map(|(_, r)| r.trim().to_string()));
    let caught = lines.iter().find(|l| up(&l.text).trim_start().starts_with("CAUGHT"));
    let caught_date = caught.and_then(|c| {
        let rest = c.text.trim()[6..].trim().to_string();
        if rest.chars().filter(|ch| ch.is_ascii_digit()).count() >= 6 { Some(rest) } else { right_of(lines, c).map(|r| r.text.trim().to_string()) }
    });
    let caught_place = caught.and_then(|c| {
        lines.iter().filter(|o| o.t > c.b - 0.002 && o.t - c.b < 0.03 && !std::ptr::eq(*o, c) && o.l < c.r).min_by(|a, b| a.t.total_cmp(&b.t))
    }).map(|l| l.text.trim().to_string());
    let mut activities = Vec::new();
    for (label, key) in [
        ("Walk together", "walk_km"),
        ("Give your buddy a treat", "treats"),
        ("Play together", "play"),
        ("Battle together", "battles"),
        ("Take a snapshot", "snapshots"),
        ("Visit a new place", "new_places"),
        ("Follow a Route together", "routes"),
    ] {
        // OCR sometimes clips the end of a label ("Battle tog", "Play togethel").
        let stem = &label[..label.len().min(10)];
        if let Some(v) = lines.iter().find(|l| l.text.trim().starts_with(stem) && l.l < 0.4).and_then(|l| right_of(lines, l)) {
            let t = v.text.trim();
            let value: String = t.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
            if !value.is_empty() {
                activities.push((key.to_string(), value));
            }
        }
    }
    vec![Fact::BuddyHistory { species, days, last_together, caught_date, caught_place, activities }]
}

fn number(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    if t.is_empty() || !s.trim().chars().all(|c| c.is_ascii_digit() || ",. ".contains(c)) { None } else { t.parse().ok() }
}

/// A medal page: title, description, the big progress number and "/goal" under it.
pub fn medal_detail(lines: &[Line]) -> Vec<Fact> {
    // The big number: digits only, in the upper middle of the page.
    // Large digits only ("/20" under a missed "5" must not pass for the progress), except the
    // smaller number on a completed medal's coin, which sits lower down.
    let Some(big) = lines
        .iter()
        .filter(|l| l.t > 0.2 && l.t < 0.45 && (l.b - l.t > 0.025 || l.t > 0.35) && number(&l.text).is_some())
        .min_by(|a, b| a.t.total_cmp(&b.t))
    else {
        return vec![];
    };
    let progress = number(&big.text).unwrap();
    // The title above, in the same column. Mid-swipe the neighbouring medal's title shows at the
    // edge too, or this one is cut by it: skip those frames.
    let titles: Vec<&Line> = lines.iter().filter(|l| l.t > 0.05 && l.t < 0.11).collect();
    if titles.len() != 1 {
        return vec![];
    }
    let title = titles[0];
    if title.l < 0.03 || title.r > 0.97 || (title.cx() - big.cx()).abs() > 0.15 || title.text.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return vec![];
    }
    // The description names the next goal ("Explore 10,000 km.").
    let described: Vec<f64> = lines
        .iter()
        .filter(|l| l.t > title.b - 0.005 && l.b < big.t)
        .flat_map(|l| l.text.split_whitespace().filter_map(|w| number(w.trim_end_matches(['.', ',']))).collect::<Vec<_>>())
        .collect();
    // "/10,000" under the big number. ML Kit reads the slash as "1" ("110,000"): then the goal is
    // what's left once it's dropped, if the description agrees.
    let goal = lines
        .iter()
        .find(|l| l.t > big.t && l.t - big.b < 0.02 && (l.cx() - big.cx()).abs() < 0.08)
        .and_then(|l| {
            let t = l.text.trim();
            if let Some(rest) = t.strip_prefix('/') {
                return number(rest.trim());
            }
            let rest = t.strip_prefix(['1', 'l', 'I', '|'])?;
            number(rest).filter(|g| described.contains(g))
        })
        .map(|g| g as u32);
    // A completed medal shows only the number (on the coin). It must reach the count its
    // description names ("Register 100 Pokémon…"); event medals show a year ("February 2024").
    if goal.is_none() {
            match described.first().copied() {
            Some(c) if !(1990.0..=2100.0).contains(&c) && progress >= c => {}
            _ => return vec![],
        }
    }
    // Titles are capitalised: a leading lowercase "l" is a misread "I" ("ldol" → "Idol").
    let name = title.text.trim();
    let name = if let Some(rest) = name.strip_prefix('l') { format!("I{rest}") } else { name.to_string() };
    vec![Fact::Medal { name, progress, goal }]
}

/// The transfer confirmation: "Do you want to transfer 8 / Pokémon to the professor?" (the
/// sentence wraps over two lines) or "… transfer Wooloo to the professor?".
pub fn transfer_dialog(lines: &[Line]) -> Vec<Fact> {
    let Some(i) = lines.iter().position(|l| up(&l.text).contains("WANT TO TRANSFER")) else { return vec![] };
    let first = &lines[i];
    let next = lines.iter().filter(|o| o.t > first.t && o.t - first.b < 0.02).min_by(|a, b| a.t.total_cmp(&b.t));
    let sentence = format!("{} {}", first.text.trim(), next.map(|n| n.text.trim()).unwrap_or(""));
    let Some(rest) = sentence.split_once("transfer ").map(|(_, r)| r) else { return vec![] };
    let Some((what, _)) = rest.split_once(" to the professor") else { return vec![] };
    let what = what.trim();
    let count = what.strip_suffix("Pokémon").or_else(|| what.strip_suffix("Pokemon")).and_then(|n| n.trim().parse::<u32>().ok());
    let name = if count.is_some() { None } else { Some(what.to_string()) };
    vec![Fact::TransferConfirm { count, name }]
}

/// "Are you sure you want to delete / the testDelete tag?" (wraps over two lines).
pub fn tag_delete_dialog(lines: &[Line]) -> Vec<Fact> {
    let text: String = {
        let mut v: Vec<&Line> = lines.iter().filter(|l| l.t < 0.6).collect();
        v.sort_by(|a, b| a.t.total_cmp(&b.t));
        v.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join(" ")
    };
    let Some(rest) = text.split_once("delete the ").map(|(_, r)| r) else { return vec![] };
    let Some((tag, _)) = rest.rsplit_once(" tag?").or_else(|| rest.rsplit_once(" tag")) else { return vec![] };
    let tag = tag.trim();
    if tag.is_empty() { vec![] } else { vec![Fact::TagDeleteConfirm { tag: tag.to_string() }] }
}

/// Multi-select mode in storage: "SELECT ALL" at the top, "TRANSFER (n)" at the bottom.
pub fn select_mode(lines: &[Line]) -> Option<Fact> {
    if !lines.iter().any(|l| l.t < 0.1 && up(&l.text).replace(' ', "") == "SELECTALL") {
        return None;
    }
    let selected = lines.iter().find_map(|l| {
        let t = up(&l.text);
        t.trim().strip_prefix("TRANSFER").and_then(|r| r.trim().trim_start_matches('(').trim_end_matches(')').trim().parse::<u32>().ok())
    });
    Some(Fact::SelectMode { selected })
}

/// Today tab: the "Pokémon in Gyms" section (between its heading and "Pokémon at Power Spots").
pub fn gym_defenders(lines: &[Line]) -> Vec<Fact> {
    let is_timer = |t: &str| {
        let parts: Vec<&str> = t.trim().split(':').collect();
        parts.len() >= 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    };
    let head = lines.iter().find(|l| up(&l.text).replace(' ', "").contains("POKÉMONINGYMS") || up(&l.text).replace(' ', "").contains("POKEMONINGYMS"));
    let end = lines.iter().find(|l| up(&l.text).replace(' ', "").contains("POWERSPOTS"));
    let top = head.map_or(0.0, |h| h.b);
    let bottom = end.map_or(1.0, |e| e.t);
    // Without the heading, the timers are only trusted if the next section's heading is visible.
    if head.is_none() && end.is_none() {
        return vec![];
    }
    let mut timers: Vec<&Line> = lines.iter().filter(|l| l.t > top && l.b < bottom && is_timer(&l.text)).collect();
    timers.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.l.total_cmp(&b.l)));
    if timers.is_empty() {
        return vec![];
    }
    let defenders = timers
        .iter()
        .map(|t| {
            let name = lines
                .iter()
                .filter(|n| n.b <= t.t + 0.005 && t.t - n.b < 0.03 && (n.cx() - t.cx()).abs() < 0.08 && !is_timer(&n.text))
                .max_by(|a, b| a.b.total_cmp(&b.b))
                .map(|n| n.text.trim().to_string());
            (name, t.text.trim().to_string())
        })
        .collect();
    vec![Fact::GymDefenders { defenders, complete: head.is_some() && end.is_some() }]
}

/// The screen a page really is, judged by its text (more reliable than the thumbnail classifier
/// for pages whose look varies a lot: a friend's buddy, team colour and background). Never a
/// Pokémon detail page: that one stays with the classifier.
pub fn content_label(lines: &[Line]) -> Option<&'static str> {
    let has = |t: &str| lines.iter().any(|l| up(&l.text).replace(' ', "").contains(t));
    // A friend's page sliding in over the user's own still shows the ME / FRIENDS / SOCIAL tabs:
    // its friendship row and SEND GIFT decide first.
    if is_friend_page(lines) {
        return Some("friend_profile");
    }
    if has_profile_tabs(lines) && (has("TOTALACTIVITY") || has("DISTANCEWALKED") || has("WEEKLYPROGRESS")) {
        return Some("profile_me");
    }
    if has("WANTTODELETE") && has("TAG") {
        return Some("tag_delete_dialog");
    }
    if has("CREATETAG") || has("EDITTAG") {
        return Some("tag_edit");
    }
    if has("HAVETHISTAG") {
        return Some("tags");
    }
    if lines.iter().any(|l| l.t < 0.15 && up(&l.text).starts_with("TAG ") && up(&l.text).contains("POK")) || has("ADDNEWTAG") {
        return Some("tag_assign");
    }
    if has("TOTHEPROFESSOR") && has("WANTTOTRANSFER") {
        return Some("transfer_dialog");
    }
    if (has("POKÉMONINGYMS") || has("POKEMONINGYMS")) && has("DAILYACTIVITIES") || has("POKÉMONATPOWERSPOTS") {
        return Some("research_today");
    }
    if has("TOTALGYMACTIVITY") {
        return Some("gym_detail");
    }
    if has("TOTALDAYSSPENTTOGETHER") || has("ACTIVITIESWITHTHIS") {
        return Some("buddy_history");
    }
    None
}

fn league_header(text: &str) -> Option<&'static str> {
    let t = up(text).replace([' ', '&'], "");
    [("GREATLEAGUE", "great"), ("ULTRALEAGUE", "ultra"), ("MASTERLEAGUE", "master"), ("GYMSRAIDS", "raids"), ("POWERSPOTS", "max")]
        .into_iter()
        .find(|(k, _)| t == *k)
        .map(|(_, v)| v)
}

/// Battle → Party tab: each saved party (name, then a row of 3 "CP n" with the Pokémon's names
/// below) under its league header. A party counts only when its name and all 3 CPs are visible.
pub fn battle_parties(lines: &[Line]) -> Vec<Fact> {
    let u = |l: &Line| up(&l.text).replace(' ', "");
    // The delete question and the party editor cover the list.
    if lines.iter().any(|l| { let t = u(l); t.contains("DELETE") || t.contains("SELECTYOURPOK") }) {
        return vec![];
    }
    let headers: Vec<(&str, f32)> = lines.iter().filter_map(|l| league_header(&l.text).map(|k| (k, l.cy()))).collect();
    // CP tokens with their column centre (a merged "CP 3305 CP 2706 CP 2341" is split evenly).
    let mut cps: Vec<(u32, f32, f32, f32)> = Vec::new(); // cp, cx, top, bottom
    for l in lines.iter().filter(|l| l.t > 0.08) {
        let parts: Vec<&str> = l.text.split_whitespace().collect();
        let mut toks: Vec<u32> = Vec::new();
        let mut i = 0;
        while i < parts.len() {
            let p = up(parts[i]);
            if p == "CP" && i + 1 < parts.len() {
                if let Some(n) = num(parts[i + 1]) { toks.push(n as u32); }
                i += 2;
            } else if let Some(r) = p.strip_prefix("CP").filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit() || c == ',')) {
                if let Some(n) = num(r) { toks.push(n as u32); }
                i += 1;
            } else {
                toks.clear();
                break;
            }
        }
        let k = toks.len() as f32;
        for (j, cp) in toks.iter().enumerate() {
            let cx = l.l + (l.r - l.l) * (j as f32 + 0.5) / k;
            cps.push((*cp, cx, l.t, l.b));
        }
    }
    cps.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
    // Rows of 3 at the same height.
    let mut rows: Vec<Vec<(u32, f32, f32, f32)>> = Vec::new();
    for c in cps {
        match rows.last_mut() {
            Some(r) if (r[0].2 - c.2).abs() < 0.012 => r.push(c),
            _ => rows.push(vec![c]),
        }
    }
    let mut out = Vec::new();
    for mut row in rows.into_iter().filter(|r| r.len() == 3) {
        row.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        let (top, bottom) = (row[0].2, row[0].3);
        // The party name: the line just above the CP row, near the middle, not a header.
        let Some(name) = lines
            .iter()
            .filter(|l| l.b < top && top - l.b < 0.075 && l.cx() > 0.3 && l.cx() < 0.7 && l.r - l.l < 0.45 && league_header(&l.text).is_none() && !up(&l.text).starts_with("MAX CP") && l.text.chars().filter(|c| c.is_alphanumeric()).count() >= 2)
            .max_by(|a, b| a.b.partial_cmp(&b.b).unwrap())
        else { continue };
        // Names under the cards (~0.1 below the CP), words split into the 3 columns.
        let mut names: [Option<String>; 3] = [None, None, None];
        for l in lines.iter().filter(|l| l.t > bottom + 0.06 && l.t < bottom + 0.16) {
            let words: Vec<&str> = l.text.split_whitespace().collect();
            let k = words.len() as f32;
            for (j, w) in words.iter().enumerate() {
                let cx = l.l + (l.r - l.l) * (j as f32 + 0.5) / k;
                let col = row.iter().enumerate().min_by(|a, b| (a.1 .1 - cx).abs().partial_cmp(&(b.1 .1 - cx).abs()).unwrap()).map(|x| x.0).unwrap();
                if (row[col].1 - cx).abs() < 0.12 && w.chars().filter(|c| c.is_alphanumeric()).count() >= 2 {
                    names[col] = Some(w.to_string());
                }
            }
        }
        // The game's own suggestion under Gyms & Raids isn't a saved party.
        if up(&name.text).starts_with("RECOMMENDED") {
            continue;
        }
        let league = headers.iter().filter(|h| h.1 < name.t).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|h| h.0);
        out.push(Fact::BattleParty {
            league: league.map(str::to_string),
            name: name.text.trim().to_string(),
            members: row.iter().zip(names).map(|(c, n)| (c.0, n)).collect(),
        });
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
        "gym_detail" => gym_detail(lines),
        "gym_badges" => gym_badges(lines),
        "buddy_history" => buddy_history(lines),
        "battle_parties" => battle_parties(lines),
        "medal_detail" => medal_detail(lines),
        "research_today" => gym_defenders(lines),
        "transfer_dialog" => transfer_dialog(lines),
        "tag_delete_dialog" => tag_delete_dialog(lines),
        "storage_grid" | "storage_search" => {
            let mut v = storage_grid(lines);
            v.extend(storage_search(lines));
            v.extend(select_mode(lines));
            v
        }
        _ => vec![],
    });
    out
}
