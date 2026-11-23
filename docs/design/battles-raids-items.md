# OverPoke: Battles, Parties, Raids & Item Bag

Status: draft v1 (2026-11-23). Read-only, as always: OverPoke never taps attacks, never joins raids, never uses items.

## 1. Battle tracking

| Battle type | Captured from | Data |
|---|---|---|
| **GO Battle League** | Match start (both teams' leads), end screen | League, your team, opponent's revealed Pokémon, win/loss, rank/ELO snapshot, date |
| **Team GO Rocket** (grunts, leaders, Giovanni) | Pre-battle lineup screen, result | Opponent lineup, your team, result, shadow caught |
| **Trainer battles** (friends / leaders) | Start + result | Opponent, league, result |
| **Max Battles** (Dynamax / Gigantamax) | Lobby, result | Boss, your team, result, catch |

### Features
- **GBL stats:** win rate per team, per lead, per league, per season. "Your Medicham lead wins 58%". Most common opponent Pokémon this week.
- **Set history:** each set of 5 with ELO/rank change.
- **Rocket lineup log:** which leader lineups you've faced → suggest your counter team from your DB.
- *(Optional, later)* **In-battle info overlay:** the opponent's possible moves and typing from the revealed species. This is passive reading only and never taps. Low priority.

## 2. Battle party tracking

- Parties are read from the **Battle Party** screen (name + 3 Pokémon, linked to Pokémon IDs when visible).
- **Party health check:** "Party 'GL main' contains a Pokémon you transferred" or "…not powered to the league cap yet".
- **Auto-suggest parties** from your DB: best GL/UL/ML teams by PvP rank and type coverage; raid parties per boss.
- Party ↔ purpose link: Pokémon in a saved party get their purpose code suggested automatically (Ⓟ / Ⓡ).

## 3. Raid tracking

| Captured from | Data |
|---|---|
| Raid lobby | Boss, tier, gym, remote or in person, lobby size, your party |
| Raid result | Win/loss, time left, damage/bonus |
| Catch screen | Caught or fled, balls used, **IV check** (raid level is fixed → IVs from CP alone) |
| Remote invite | Inviter (→ friends tracker) |

### Features
- **Raid log:** bosses done, catch rate, shinies per boss ("Shiny Rayquaza: 1 in 37 raids").
- **Instant raid IV:** on the catch screen, the CP at level 20/25 (weather boosted) → IVs → nickname, all automatic.
- **Pass usage:** remote vs. in-person passes per week (links to the item bag).
- **Boss counters** from your own Pokémon (DB), not generic lists.

## 4. Item bag tracking

- **Bag sweep:** the bag screen shows the total `used / max` (checksum!) and each item's count.
- **Snapshots** over time → usage graphs ("you use ~40 Ultra Balls/day").
- **Alerts:**
  - "Bag 97% full" (computed from the last sweep)
  - "Only 3 Ultra Balls left before Community Day"
  - "Remote Raid Passes: 0"
- **Cleanup suggestions:** "Bag full: you have 320 Potions and 0 Hyper Potions, discard ~200 Potions". Discarding stays your own tap.
- **Incense / Lure / Star Piece / Lucky Egg log** when activated (seen on the active-item indicator on the map, **VERIFY**).
- Links: quests ("use 5 Golden Razz") ↔ bag; raids ↔ passes.

## 5. Open questions
- [ ] Screenshots: GBL start + end screens, Rocket lineup screen, Battle Party screen, raid lobby, raid result, raid catch screen, item bag (top + scrolled), active items on the map
