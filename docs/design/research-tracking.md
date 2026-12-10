# OverPoke: Research & Quest Tracking

Status: draft v1 (2026-11-23). Same rule as everything else: OverPoke **reads** the research screens, and **never** claims, taps or spins for you.

## 1. What the game shows (late 2026, **VERIFY** with screenshots)

Research screen with three tabs:

| Tab | Contains | Notable data on screen |
|---|---|---|
| **Today** | Daily field research stamps (7-day breakthrough), **Timed Research** | Stamp count, timed-research deadline |
| **Field** | Tasks from spinning PokéStops | Task text, progress `x/y`, reward icon. No expiry |
| **Special** | Special Research stories, plus finished Timed Research | Story name, `Step n of m`, task list per step |

Other moments OverPoke can catch passively:
- **Quest popup after a spin** (**VERIFY** layout) → a new field task was received
- **Reward / encounter screens** after claiming → task completed
- **Updated Catch Summary** (Nov 2026 redesign) → catch progress toward tasks

## 2. Features

### Core (auto, no buttons)
1. **Quest log:** every time you open a research tab, OverPoke OCRs the tasks and updates its DB. Each task has its text, progress, reward, source (field / timed / special story + step) and first/last seen.
2. **Deadline alerts:** timed research with an end date → a local Android notification, e.g. "Duolingo Timed Research ends in 2 days, 3 tasks unclaimed". A notification is our own app's UI, not game input, so it's ToS-safe.
3. **Unclaimed reward reminder:** a task at `y/y` that hasn't been claimed → reminder (timed research disappears with unclaimed rewards).
4. **Breakthrough streak:** tracks the 7 daily stamps and warns if today's isn't done.

### Smart (uses the Pokémon DB)
5. **Quest helper overlay:** when a task needs Pokémon actions, OverPoke suggests *which* Pokémon from your DB:
   - "Power up 5 times" → cheapest Ⓧ / Ⓠ candidates
   - "Transfer 10 Pokémon" → copies a search string of Ⓧ transfer candidates
   - "Evolve a Grass-type" → which of your Pokémon qualify and are worth evolving (good IVs / PvP rank)
   - "Trade a Pokémon" → your Ⓣ trade bait
6. **Catch-type hints:** active "Catch 5 Fire-type" → a small overlay chip on the map/encounter screen counts progress (read from the research tab, not guessed).
7. **Special research progress:** story list with % complete and the next step's tasks, shown in OverPoke without opening the game.

### Later / optional
8. **Quest value rating:** a known task → reward table (from community data: **VERIFY** licence/source) → "keep or delete this task?" Deleting stays a manual tap.
9. **History & stats:** quests done per week, shiny encounters from research, etc.

## 3. Detection pipeline

```
frame → screen classifier ──┬─ Research/Today   → parse stamps + timed research cards
                            ├─ Research/Field   → parse task cards (text, x/y, reward)
                            ├─ Research/Special → parse story list / step view
                            ├─ Quest popup      → new task
                            └─ Reward screen    → mark task done
                    ↓
       normalise task text (fuzzy match against known tasks)
                    ↓
       reconcile with DB (same as inventory: complete view ⇒ authoritative)
```

The same reconciliation rule as Pokémon storage applies: if the Field tab is fully visible and a stored task isn't there → it was completed or deleted → archive it.

## 4. Open questions

- [ ] Screenshots: Today, Field, Special tabs, a Special story step view, the post-spin quest popup
- [ ] How many field research slots are there currently?
- [ ] Does timed research show an exact end time or just "X days left"?
