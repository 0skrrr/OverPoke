# OverPoke: Nickname Scheme & Pokémon ID

Status: draft v2 (2026-11-23). Items marked **VERIFY** must be tested in-game.

## 1. Constraints

| Constraint | Value | Source |
|---|---|---|
| Nickname length | 12 characters; circled digits count as 1 | ✅ tested by user |
| Rename frequency | Unlimited for Pokémon | Research |
| Sorting | Name sort uses the nickname; `?` and digits sort before letters | ✅ tested by user |
| Search | Matches from the **start** of a name or nickname | ✅ tested by user (some guides claim substring matching, but the user's test wins) |
| Search: reserved terms | Keywords and numbers take priority over names (e.g. a nickname "100iv" isn't found by "100") | Research |
| Search: operators | `,` = OR, `&` = AND, `!` = NOT, `+` = family. Case-insensitive, no parentheses | Research |
| Trades | Received Pokémon **keep** the sender's nickname. IVs re-roll | ✅ tested by user |
| Storage max | 13,150 / 13,500 | Research |
| Applying the name | User pastes it manually. Never auto-typed (ToS) | Hard rule |

## 2. Design principles

1. **The nickname answers "why do I keep this?"** Shiny, shadow, lucky, costume, background and legendary are already **native search terms** (`shiny`, `shadow`, `lucky`, `costume`, `background`…), so the nickname doesn't need to make them searchable. It covers what the game *can't* show: purpose, IVs, PvP rank, who a trade is for.
2. **Prefix-only search means the first characters are the searchable key.** So: purpose glyph, then ID.
3. **The ID comes early.** It survives truncated names in the grid (**VERIFY** truncation) and makes every Pokémon findable by search.
4. **Only the ID must be machine-readable.** Everything else is for the human; the DB holds the real data.

## 3. Layout (12 chars)

```
 Ⓟ K7Q ⓪⑮⑮ G3U4
 │  │   │    └── Payload: purpose-specific, ≤5 chars (flags / rank / note)
 │  │   └─────── IVs as circled digits ⓪–⑮ (Atk/Def/HP)
 │  └─────────── ID: 3 chars, Crockford base32
 └────────────── Purpose glyph (circled letter): unique search key
```

### Why a circled-letter glyph instead of a plain letter

Search is prefix-based, so a plain `P` would also match Pikachu, Pidgey, Psyduck… No species name starts with `Ⓟ`, and it isn't a search operator. So:

- Search `Ⓟ` → **all PvP keepers**, nothing else
- Search `ⓅK7Q` → **exactly one Pokémon**
- Search `ⓅK7Q,ⓉA3B,Ⓒ9XZ` → **any set OverPoke chooses** (OR operator)

Nobody wants to type `Ⓟ` on a keyboard, so OverPoke copies search strings to the clipboard and you paste them into the search bar. (**VERIFY** circled letters work in search. If not, fall back to an ASCII prefix that no species starts with, e.g. `_P`.)

### Purpose glyphs

| Glyph | Purpose | Payload |
|---|---|---|
| Ⓟ | PvP keeper | League + rank, e.g. `G3U4` (best two) |
| Ⓡ | Raid / PvE attacker | IV% or short moveset tag |
| Ⓗ | Hundo / nundo | `100` / `000` |
| Ⓒ | **Collection**: kept for being special | Flag glyphs (see below) |
| Ⓣ | Trade: reserved or bait | Friend initials / note |
| Ⓑ | Buddy / sentimental | free |
| Ⓧ | Transfer candidate (kept until dust/candy event, etc.) | reason |
| Ⓠ | Undecided: review later | none |

### Multiple reasons (e.g. event *and* shiny)

There is **one purpose per Pokémon**, the *main* reason it's kept. Other qualities go in the payload as flags:

| Flag | Meaning |
|---|---|
| ✦ | shiny |
| ♛ | event / costume |
| ▣ | special or location background |
| ◆ | shadow |
| ◇ | purified |
| ★ | lucky |
| ⬡ | Dynamax / Gigantamax |

Examples:
- Event costume shiny Pikachu kept for the collection → `ⒸK7Q⑤③⑫✦♛`
- Same, but also a strong PvP pick → `ⓅK7Q⑮⑮⑭G3✦` (PvP is the main reason, shiny shown as a flag)
- Shiny lucky trade bait for Anna → `ⓉA3B⑦⑦⑨AN✦★`

**Default priority** when OverPoke auto-suggests: Ⓣ > Ⓟ > Ⓡ > Ⓗ > Ⓒ > Ⓑ > Ⓠ > Ⓧ (user-configurable). A Pokémon reserved for a trade is a trade *first*, whatever else it is.

For pure attribute searches, use the game: `shiny&costume`, `shiny&background`, `shadow&4*`. OverPoke can generate these as well.

## 4. The Pokémon ID

- **Alphabet:** Crockford base32 `0-9 A-H J K M N P-T V-Z` (no I L O U). OCR maps lookalikes back (O→0, I/L→1).
- **Length:** 3 chars = 32,768 IDs, more than the 13,500 storage max. Retired IDs are reused oldest-first only when the space is exhausted.
- **Validation:** the ID is always checked together with the species, form and CP read from the same screen. That acts as the checksum.
- **Lifecycle:**
  1. Scanned → DB row with a provisional ID → nickname copied to the clipboard.
  2. Seen again with that ID in its nickname → **confirmed**.
  3. Same ID with a new species/form → **evolved** (history kept).
  4. Absent from a complete sweep → **missing** → absent again on the next sweep → **archived** (undo available).

### Trades keep nicknames: handling foreign or stale IDs

Because received Pokémon **keep** their nickname, OverPoke may see:

- **Your own Pokémon traded back to you:** its old ID is archived, and the IVs have re-rolled.
- **A friend's OverPoke-style nickname:** an ID that collides with one of yours.

Rule: **an ID is trusted only if the fingerprint matches the DB record.** If the Pokémon carries the `traded` marker (native search term `traded`; **VERIFY** whether it's also visible on the detail page) and its ID points to a different, archived or active record → treat it as **new**, assign a fresh ID, and ask for a re-paste. It is also worth adding `!traded` sanity checks during sweeps.

## 5. Open questions

- [ ] Do circled letters (Ⓟ) work in the search bar and match by prefix?
- [ ] Does the grid truncate long nicknames? If so, how many chars are shown?
- [ ] Is the `traded` status visible on the detail screen?
- [ ] Does the profanity filter reject any glyph + ID combos?
