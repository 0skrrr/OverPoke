# OverPoke: Friends Tracking

Status: draft v1 (2026-11-23). Read-only: OverPoke never sends gifts, opens gifts or adds or removes friends. It records what it sees while you do it yourself.

## 1. Data per friend

| Field | How it's captured | Notes |
|---|---|---|
| Trainer name, team, level | Friend profile / list | Trainer name is the identity key (**VERIFY**: names can change, but rarely) |
| Friendship level (Good → Best) | Hearts in list / profile | |
| Days to next level | Profile ("X days left", **VERIFY**) | → Best Friend ETA |
| **Last gift received** | Gift-open screen shows the sender | Exact timestamp |
| **Last gift sent** | Send-gift confirmation screen | Exact timestamp |
| Gift waiting from them | Gift icon on list card | Snapshot each time the list is viewed |
| **Friends since** | Profile "Friends since" (**VERIFY** if shown); else the first date OverPoke saw them | Mark as *approx* if inferred |
| Lucky Friend status | Lucky icon on list / profile | Track start, so we know when it was used |
| Trades with them | Trade screens: count, last trade, special trades | |
| **Postcard origin / Vivillon pattern** | Gift-open postcard shows the stop name + location → region → pattern | Feeds the Vivillon tracker |
| Raid invites | Remote raid invite screen shows the inviter | Count, last invite |
| **Custom properties** | Set in OverPoke | `local`, groups (e.g. "work", "Discord raid group"), notes, "has Vivillon pattern X" |

## 2. Features

### Automatic tracking
- **Gift ledger:** sent and received timestamps per friend, plus a 30-day gift balance ("you sent 12, got 3").
- **Daily gift checklist:** "Still to send today: 14 friends". Ordered by friendship level closest to the next tier, then by who sent you one.
- **Friendship ETAs:** "Best Friends with Anna in 6 days if you keep interacting". Pair it with Lucky Egg planning (Best Friend = 100k XP).
- **Inactive detection:** no gift from them in N days (default 30) → shown on an "inactive" list. Removing them stays your own tap.
- **Lucky Friend log:** who is Lucky now, and when it was triggered → reminder to trade before it's used up.

### Groups & properties
- Tag friends with any properties: `local`, `raid group`, `traveller`, `Vivillon source`, `trade partner`, plus your own.
- In-game, **friend nicknames** can mirror groups (e.g. prefix `Ⓛ` for local). **VERIFY**: friend nickname changes are reportedly rate-limited (~1 per hour), so keep it optional.

### Vivillon / postcards
- Every opened gift's postcard → location → **Vivillon pattern region**.
- Matrix of "patterns you have / missing / which friend can supply them". This links to the Pokémon DB (owned Vivillon patterns from detail scans).

### Gifts, postcards & stickers (detail)

**Per gift** (from the gift-open sequence; **VERIFY** layout with screenshots):

| Field | Source |
|---|---|
| Sender | "Gift from X" |
| PokéStop name + photo | Postcard: the stop where the sender got it |
| Location / region (country, city) | Postcard text → region → Vivillon pattern |
| Sticker attached by the sender | Sticker on the postcard (one per gift) |
| Contents | Item list on open: balls, potions, revives, berries, stardust, **7 km egg**, evolution items, stickers… (exact set **VERIFY**) |
| Opened at | Timestamp |
| Saved to Postcard Book? | Pin / save action (book capacity reportedly 350) |

**Features**
- **Gift contents stats:** what each friend's gifts usually contain, egg rate per 100 gifts, "7 km eggs from gifts this month".
- **Postcard map:** every postcard on a world map. Countries / regions collected, which friend sent which.
- **Postcard Book tracker:** count vs. capacity, favourites, duplicates (same stop sent many times).
- **Sticker collection:**
  - Inventory from the sticker screen (sweep → counts per sticker).
  - Where each came from (gift, shop, event).
  - Which stickers friends send you, and which you send them ("you've sent Anna the same Pikachu sticker 40 times").
  - Missing stickers per event.
- **Your sent gifts:** which stop and sticker you sent to whom (from the send-gift screen), so you don't keep sending a friend the same postcard.

### Other ideas
- **Trade planner:** friends at Best friendship (cheapest special trades) × your Ⓣ trade bait.
- **Birthday / anniversary:** "1 year friends with X", for fun.
- **Remote raid helper:** friends who invite you most often.

## 3. Detection points

```
Friend list (scroll)  → sweep: levels, gift icons, lucky icons (reconcile = friend removed?)
Friend profile        → level, days left, friends since, stats
Gift open + postcard  → gift received, sender, location
Send gift confirm     → gift sent, recipient
Trade screens         → trade log
Raid invite           → inviter
```

The friend list uses the same reconciliation rule as storage: a complete sweep where someone is missing → they unfriended you, or you removed them → archived (history kept).

## 4. Open questions
- [ ] Screenshots: friend list, friend profile, gift-open screen with postcard, send-gift screen
- [ ] Does the profile show "Friends since"?
- [ ] Does the list show the friend count (a checksum for sweeps)?
