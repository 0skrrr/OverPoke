# OverPoke: Medals, Gym Badges & Trainer Stats

Status: gym badges, medals and Buddy History implemented (2026-11-25). Read-only, as always.

## Implemented
- **Gym badge page** (`gym_detail`): name (wrapped titles joined), victories, time defended,
  treats, and the "TIME DEFENDING" timer when one of your Pokémon is in that gym. Skipped while
  swiping between badges (title off-centre). **Tier from the diamond frame's colour**, walking in
  from the left so the photo inside never counts: bronze ≈ 222,148,100, silver ≈ 152,187,200,
  gold ≈ 235,200,70 (shaded edges told apart by green); no frame = no badge level. Platinum's
  colour hasn't been seen yet: unknown tiers never overwrite a stored one.
- **Gym badge grid** (`gym_badges`): names; ones cut short ("…", read as "." or ".." by ML Kit)
  are merged with the full name when the badge page is opened. Gym names also match with a few
  characters off (accents dropped by OCR).
- **Buddy History** (`buddy_history`): days together, last time together, caught date and place,
  walk km, treats, play, battles, snapshots, new places, routes. The two scroll halves are merged
  per species; the species must be a real Pokémon name.
- **Medal page** (`medal_detail`): name, progress (km medals keep decimals), next goal; one
  snapshot a day for "gained since". ML Kit reads the slash of "/10,000" as "1": a goal line
  without the slash counts only if dropping that "1" gives the number the description names.
  The progress must be large digits (or the smaller number on a completed medal's coin, lower
  down); mid-swipe frames (two titles, or one cut by the edge) and event medals are skipped. A
  tier view showing a lower tier as complete never replaces a higher goal.
- Trainer tab → "Gym badges" (gyms with a defender first, then by tier), "Medals" (closest to the
  next goal first) and "Buddies".

## Screens judged by their text
The thumbnail classifier confuses pages whose look varies (a friend's buddy, team colour,
background). After OCR, `screens::content_label` overrules it: "FRIENDSHIP LEVEL" → friend
profile, "TOTAL GYM ACTIVITY" → gym badge page, "TOTAL DAYS SPENT TOGETHER" → Buddy History,
ME/FRIENDS/SOCIAL tabs → own profile. The own-profile reader also refuses pages without those
tabs, so a friend's "Distance Walked" can never become the user's.

## 1. What to track

| Thing | Captured from | Data |
|---|---|---|
| **Medals** (Jogger, Collector, type medals, Best Buddy…) | Profile → Medals grid + medal detail | Name, tier (none/bronze/silver/gold/platinum), current count, next threshold |
| **Gym badges** | Profile → Gym badges list + badge detail | Gym name, badge level, progress to next, last visit, location (photo/name) |
| **Event / special badges** | Medals section | Event name, date obtained |
| **Trainer stats** | Profile: total XP, level, distance walked, caught, stops visited, start date | Snapshots over time |
| **Routes** | Routes list (nearby / saved / created) + route detail + route-complete screen | Name, creator, distance, times completed, last completed, route badge level (**VERIFY**), likes, Zygarde cells earned |
| **Pokédex** | Pokédex screen | Seen / caught / shiny / lucky / shadow / purified per species (**VERIFY** what's shown) |

## 2. Features

- **Progress history:** every visit to the medal screen adds a snapshot → graphs ("Jogger: +34 km this month").
- **Platinum ETAs:** at your current rate, "Platinum Fisher in ~40 days". Show the closest medals to their next tier.
- **Gym badge map:** your gyms with their badge levels. "3 gyms are 1 visit away from gold". Visits are logged when you're on the gym screen.
- **Routes log:** every completed route (from the route-complete screen) with date, distance and cells. Favourites and "not done in X days". Combine with Jogger / Route-related medal ETAs.
- **Type medal helper:** your weakest type medals → link to the quest helper and catch hints.
- **Weekly / monthly recap:** XP gained, Pokémon caught, gifts sent, quests done, all combined from every tracker.
- **Pokédex gaps:** missing shinies / luckies / shadows, plus which friends can trade them (links to the friends tracker).

## 3. Detection

```
Profile main        → level, XP, distance, start date (snapshot)
Medals grid (sweep) → all medals + tiers  (count of medals = checksum)
Medal detail        → exact count
Gym badge list      → sweep of all badges
Gym screen          → visit log, badge progress
Pokédex             → per-species flags
```

## 4. Open questions
- [ ] Screenshots: routes list, route detail, route-complete screen, profile, medal grid, a medal detail, gym badge list, a gym badge detail, Pokédex entry
