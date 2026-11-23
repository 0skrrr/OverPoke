# OverPoke: Egg Tracking

Status: draft v1 (2026-11-23). Read-only: OverPoke never assigns incubators or hatches anything for you.

## 1. Data

**Per egg** (egg inventory + egg detail screen; **VERIFY** layouts):

| Field | Source |
|---|---|
| Distance type (2 / 5 / 7 / 10 / 12 km, special eggs) | Egg icon / detail |
| Progress `x / y km` | Egg inventory |
| Incubator (unlimited / basic / super, uses left) | Egg detail |
| **Source** (PokéStop, gift, Adventure Sync, Rocket leader, event…) | Egg detail text (**VERIFY**). Inferred if not shown: 7 km + gift just opened ⇒ gift egg (→ which friend) |
| Obtained at | First time OverPoke saw it |

**Per hatch** (hatch screen):

| Field | Source |
|---|---|
| Pokémon, shiny | Hatch animation / result |
| Candy, stardust, XP | Hatch reward screen |
| **IVs** | Hatches are a fixed level, so CP alone → IVs (IV floor 10/10/10) |
| Which egg | Matched to the egg that disappeared from inventory |

## 2. Features
- **Egg inventory snapshot:** all slots, distance left, incubator state. Inventory sweeps reconcile hatched eggs (an egg disappears ⇒ hatched).
- **Hatch log:** everything hatched, with IVs, shiny and source. Nickname copied automatically (purpose suggested: hundo → Ⓗ, etc.).
- **Shiny / pool stats:** hatches per egg type, shiny rate, "14 hatches since the last shiny from 10 km".
- **Gift → egg → hatch chain:** "Anna's gift on 12 Nov → 7 km egg → shiny Galarian Ponyta". This links to the friends tracker.
- **Incubator planner:** "Put super incubators on 10 km eggs. 6.2 km left on your unlimited". Incubator use count, and when you'll run out.
- **Walking stats:** km per day (from progress deltas), combined with Adventure Sync rewards and the Jogger medal.
- **Event egg pools** (later): current pool per egg type from community data (**VERIFY** source/licence), shown on each egg.

## 3. Open questions
- [ ] Screenshots: egg inventory, egg detail (does it show the source / gift sender?), hatch screen, hatch reward screen, incubator picker
