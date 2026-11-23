# OverPoke: Medals, Gym Badges & Trainer Stats

Status: draft v1 (2026-11-23). Read-only, as always.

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
