# OverPoke: Nickname Scheme & Pokémon ID

Status: v4, implemented (2026-11-25). Goal set by the user: **OverPoke must be able to read it**.
Human readability comes second, and circled characters are out (OCR reads them as noise).

## Layout (≤ 12 characters, plain ASCII letters/digits)

```
P P  C W Q  F D E  S  G 4 0
└┬┘  └─┬─┘  └─┬─┘  │  └─┬─┘
purpose  ID    IVs  check info (≤3)
(doubled)     (hex)
```

| Part | Chars | Meaning |
|---|---|---|
| Purpose | 1–2 | The purpose letter **twice**: PP PvP · RR raid · HH hundo/nundo · CC collection · TT trade · BB buddy · XX transfer · QQ undecided. No Pokémon name starts with a doubled letter (checked against all 1,753 species/forms in a test), so the game's prefix search `PP` finds exactly the PvP keepers |
| ID | 3–5 | OverPoke ID, Crockford base32 (no I L O U), 32,768 IDs |
| IVs | 6–8 | Attack / Defense / HP in hex: 0–9, A=10, B=11, C=12, D=13, E=14, F=15 |
| Check | 9 | Position-weighted checksum of purpose + ID + IVs (Crockford). A misread name is rejected, never matched to the wrong Pokémon |
| Info | 10–12 | PvP: best rank `G3` / `U41` · Raid/Transfer/Undecided: IV % + flag · Hundo/Collection: flags in the order S shiny, E event, D shadow, L lucky, U purified |

Examples (from the tests): `RRCWQFDET93L` (15/13/14 raid, 93%, lucky) · `PP0010FF2G3` (0/15/15, Great League #3) · `HH01AFFFBS` (shiny hundo) · `XXY8R257K31` (transfer, 31%).

Names from the first layout (`<ID><IVs><purpose><check><info>`, installed briefly on 25 Nov) are still read.

## Automatic purpose (thresholds are settings: Capture → Nicknames)
In order: hundo/nundo → HH; Great or Ultra League rank ≤ *PvP limit* (50) → PP; IV % ≥ *raid minimum* (91) → RR; shiny/lucky/shadow/purified/event, or a legendary/mythical species by the Pokédex (not the user's own tags) → CC (if "keep special" is on); IV % < *XX limit* (90, the user's choice) → XX (trade/transfer away); otherwise QQ. Trade and Buddy are only set by the user (`purpose_locked`). "Apply to Pokémon already named" rebuilds suggestions after changing the thresholds.

## Changing the purpose by hand
The user may rewrite the purpose letters in the game ("XX…" → "PP…"): that's their decision. The
check character then no longer matches as written, but it does with the original purpose. Such a
name is accepted only if the saved Pokémon with that ID has exactly the IVs the name says (a
misread essentially never matches both); the written purpose is then locked for that Pokémon and
their name counts as its name: never copied over, and left alone by "Apply to Pokémon already
named".

## Flow
1. A detail page is scanned and the IVs are exact (one candidate, usually after appraising).
2. OverPoke keeps the Pokémon's ID (or adopts one read from its nickname, or assigns the next free one), builds the name and **copies it to the clipboard**. The bubble says what was copied. The user pastes it; OverPoke never types (rules).
3. Next time the name is on screen, OverPoke reads the ID + IVs back (check character verified) and recognises the Pokémon ("✓ named"), on the detail page **and in the storage grid**, so a storage scroll identifies every renamed Pokémon exactly, with IVs.

## Verified
- Rust tests: every purpose × ID × IV combination round-trips; OCR noise (spaces, O↔0, lowercase) is repaired; a single wrong IV character is rejected.
- ML Kit on the emulator (release-identical build): 10/10 rendered names read and parsed at grid and detail-page sizes.
- Full loop (v3 layout): scan → ID 000 → name → scanned with that nickname → same Pokémon, "named".

## Open
- The game's nickname filter could, rarely, reject a random letter combination: then pick another purpose or edit a character (the check letter will flag it, so OverPoke simply won't recognise it).
- Searching one Pokémon by ID: its name starts with the purpose, so search e.g. `RRCWQ`.
