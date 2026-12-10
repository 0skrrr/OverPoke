# OverPoke: Screen Catalogue (from real screenshots, 2026-11-23)

Device: 1080×2392, game version as of the 2 Nov 2026 update. 150 screenshots reviewed.
Corrections to earlier assumptions are marked **⚠**.

## Pokémon storage
- Header tabs: **TAGS | POKÉMON `664/775` | EGGS `11/12`**. The storage count is the sweep checksum ✅
- Grid: 3 columns. Each card shows **CP**, a **favourite ★**, the sprite (shiny sparkle visible), the **full nickname** (12 chars incl. circled digits fit, **no truncation** ✅) and an HP bar.
- Sort menu: Recent, Favorite, Number, HP, Name, Combat Power.
- **You already use a PokeGenie scheme**, e.g. `-✕⑮⑬⑭㉘½✕(+)`, `MYTHIC`, `SE`, `LI`. Migration plan: OverPoke parses the old scheme on the first sweep and offers to rename.

## Tags ✅ big win
- The TAGS tab lists every tag with **"N Pokémon have this tag"** → an exact checksum per tag.
- Your tags: Favorites 66, Special Events 61, Dynamax 33, Legendary 22, Shiny 12, TTSA 49, IV 4 7, LVL 1 0, Vivillion 18, Mythical 11, XXL 1, XXS 4, RegionalPokemon 2, Ditto 17, Furfrou 3, BuddyCandidate 20, LowIV 14, Gigantamax 1, STTTSA 34…
- Tag detail = a grid filtered by that tag, with the count in the header → complete-sweep reconciliation per tag.

## Pokémon detail
- Top: `CP####`, ★ favourite toggle, camera. Name + pencil, **LUCKY POKÉMON** label, HP `x/y`, **tag chips** (Special Events, Mega, Shiny…), weight/type/height, stardust, candy, candy XL, power-up cost, moves.
- Menu (≡): Pokédex, Items, Candy→XL, **Tag**, Unfavorite, **Appraise**, Transfer.
- **Appraisal** shows the IV bars **and "This Machamp was caught on 14/11/2026 around Březnice, Zlínský kraj, Czechia"** → catch date + place = an excellent fingerprint ✅
- ⚠ I didn't see the new dedicated Appraise button in these shots (it may be offscreen). VERIFY.

## Eggs ✅
- Egg grid with `x/7 km`, Bonus Storage `2/3`, "Log in tomorrow for another Daily Adventure Egg".
- **Egg detail shows "RECEIVED <place> <date>"**, e.g. "Cheonan, South Korea 26/09/2026" → for gift eggs, the place matches the gift postcard → link to the friend ✅
- Hatchable Pokémon pool shown on the egg detail.
- Incubators: count + uses left (∞, x3 "2 USE", x5 "2 USE"…).

## Research ⚠ layout differs from guides
- Top-level tabs: **GO PASS | RESEARCH**.
- GO PASS: passes (Dynamax Trails, November), rank, `95/100` progress, Basic/Deluxe reward tracks, Daily/Weekly tasks, "Time left to claim rewards".
- RESEARCH has sub-tabs **TODAY | SPECIAL** (⚠ no separate Field tab):
  - TODAY: field research stamps (Nov 19–23, 6/7 → box), field tasks with progress (`EVENT` labelled), Daily activities (PokéCoins earned 19, **Pokémon in Gyms with timers**, Power Spots, **Streaks**: daily catch/spin dots, Showcases).
  - SPECIAL: grouped by category (Event, Mythical, Daily Adventure Incense, Routes, Party Play, Legendary…), each story `Name (step/total)`, expandable to tasks + rewards, and "Completed Research (43)".

## Profile (ME | FRIENDS 108 | SOCIAL)
- ME: level 51, XP `504,297/1,580,000`, total activity (distance, caught, stops, total XP, start date 16/06/2019), weekly progress (km + reward tiers), egg widget, **Route badges** (followed routes), created routes, **Gym badges (recently visited)**, **Medals grid** (tier ring + progress bar).
- Medal detail: name, description, `7,562 / 50,000`, tier icons.
- **Vivillon Collector** is a native medal with a habitat world map and pattern grid → OverPoke doesn't need to infer patterns from postcards; it can read this screen directly ✅ (postcard → region inference stays as "which friend can supply a missing pattern").
- Gym badges: full grid with badge tier (frame colour) and name; sort by Name, Defending, Recent, Points.
- Routes: Followed 0 / Created 0, route badges.

## Friends ✅
- List: avatar, friendship hearts, **trainer name**, **friend nickname** (you already use dates! `20261121` = friends since; `0L20261123` = **local** friend?), status (ONLINE / Today / 2+ days ago), last activity ("caught Gardevoir!", "**sent you a Gift!**").
- Sort: Recent, At a raid, Online, Name, Nickname, Friendship level, Gift, Can receive a gift.
- Friend profile: name, "nickname" in quotes, buddy, level, XP, friendship hearts, Send Gift / Trade / Battle, total activity (battles won, distance, caught).
- **Send gift**: choose a postcard (stop name + region) → Add sticker (Featured/Recent/Messages/Pokémon/Characters…) → Send → toast "**Gift sent!**" ✅
- **Open gift**: postcard "Greetings from <stop>, <city, region, country>, <sender>" → pin to Postcard Book → open → contents bubbles (sticker +1, Hyper Potion +1, Potion +1, Stardust +100) ✅

## Items
- Header `ITEMS 1551/1600` → bag checksum ✅. List view with categories: Medicine, Poké Balls, Berries, Gifts, Stickers, Scrapbook, Trainer Boosts, Other Items, Passes, Lures, Key Items (Camera, Zygarde Cube, Explorer Gadget, Link Holder 700), TMs, Evolution Items, Gimmighoul Coins.
- Stickers screen: grid with counts. Postcard Book: **149/400** (⚠ not 350), grouped by month.

## Pokédex
- Caught 653, tabs: Pokémon / Shiny / Lucky / XXL / XXS / G-Max / Mega / Shadow / Purified / ★100%, per-region counts, region grid with `0001…` numbers (silhouette = not caught), filters by type and Legendary/Mythical.
- Species entry: Caught/Info/Battle tabs, per-variant collection (Shiny, ★100%, Lucky, XXL, XXS, G-Max, Shadow, Purified), my records (weights/heights), evolution, moves + damage.

## Nearby / map
- Nearby tabs: Pokémon (sightings), Raid, Power Spot (Max Particles `1,790/1,500 MP`), RSVP, Route.
- Explorer Gadget card: `42/51` catches, `23/51` spins, caught list, Pause.

## Catch flow (added 20:48)
- Encounter: pill "Doduo / CP 527", weather-boost icon, berry, ball + count.
- Throw → "Gotcha!" → **new catch summary**: "TOTAL 220 XP" (expandable), stardust 100 (+25 weather → 112), candy 3, OK.
- Then the Pokémon's detail page with fly-ins "DODUO CANDY +3", "STARDUST +125", HP 65/65, **power-up cost 1,900** (→ level 15–16.5), "WEATHER BONUS" under the moves.
- ⇒ Catch IV scan pipeline: the encounter CP + detail page CP/HP/stardust are all on screen automatically.

## Storage search ✅ (added 20:50)
- Search screen: Recent searches + **Recommended filters with counts** (Normal 112, Kanto 211, Hatched 81, Legendary 22, Shiny 27, Traded 44, Can Evolve 317, `3*,4*` 483, Can Mega Evolve 4).
- Search results header shows **`🔍(N)`** = result count → checksum for any search sweep.
- Search "litl" also matched a *nicknamed* Litleo → species-name search still works on nicknamed Pokémon (prefix on species OR nickname).
- Filter chips (Normal, Kanto, Legendary) combine with the text query.

## Shop (added 20:49)
- PokéCoins balance, Reward Road level, Global events, Limited time offers, item packs with prices (coins / CZK), upgrades (Item Bag, Pokémon Storage, Postcard Pages), Team Medallion, stickers. Read-only use: coin balance history, "storage upgrade" reminders. OverPoke never buys anything.

## Not yet captured
Raid lobby/result, GBL / Rocket battles, battle party, catch screen + new catch summary, hatch screen, trade screens.
