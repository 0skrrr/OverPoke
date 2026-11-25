# OverPoke: Nickname Scheme & Pokémon ID

Status: v3, implemented (2026-11-25). Goal set by the user: **OverPoke must be able to read it**.
Human readability comes second, and circled characters are out (OCR reads them as noise).

## Layout (≤ 12 characters, plain ASCII letters/digits)

```
C W Q  F D E  R  C  9 3 L
└─┬─┘  └─┬─┘  │  │  └─┬─┘
  ID    IVs   │  │   info (≤4): PvP ranks · IV % · hundo · flags
 (3)   (hex)  │  └── check character over the first 7 chars
              └───── purpose letter
```

| Part | Chars | Meaning |
|---|---|---|
| ID | 1–3 | OverPoke ID, Crockford base32 (no I L O U), 32,768 IDs |
| IVs | 4–6 | Attack / Defense / HP in hex: 0–9, A=10, B=11, C=12, D=13, E=14, F=15 |
| Purpose | 7 | P PvP · R raid · H hundo/nundo · C collection · T trade · B buddy · X transfer · Q undecided |
| Check | 8 | Position-weighted checksum of chars 1–7 (Crockford). A misread name is rejected, never matched to the wrong Pokémon |
| Info | 9–12 | PvP: best ranks `G3`, `U41`, `G3U4`… · Raid/other: IV % · Hundo: `100`/`000` · flags S shiny, L lucky, D shadow, U purified, E event |

Examples (from the tests): `CWQFDERC93L` (15/13/14 raid, 93%, lucky) · `0010FFPNG3` (0/15/15, Great League #3) · `01AFFFH7100S` (shiny hundo).

## Automatic purpose
Hundo/nundo → H; Great or Ultra League rank ≤ 50 → P; IV ≥ 41/45 → R; shiny/lucky/shadow/purified/event → C; IV ≤ 27/45 → X; otherwise Q. Trade and Buddy are only set by the user (`purpose_locked`).

## Flow
1. A detail page is scanned and the IVs are exact (one candidate, usually after appraising).
2. OverPoke keeps the Pokémon's ID (or adopts one read from its nickname, or assigns the next free one), builds the name and **copies it to the clipboard**. The bubble says what was copied. The user pastes it; OverPoke never types (rules).
3. Next time the name is on screen, OverPoke reads the ID + IVs back (check character verified) and recognises the Pokémon ("✓ named"), on the detail page **and in the storage grid**, so a storage scroll identifies every renamed Pokémon exactly, with IVs.

## Verified
- Rust tests: every purpose × ID × IV combination round-trips; OCR noise (spaces, O↔0, lowercase) is repaired; a single wrong IV character is rejected.
- ML Kit on the emulator (release-identical build): 10/10 rendered names read and parsed at grid and detail-page sizes.
- Full loop: scan → ID 000 → `000FDEPTG40` → scanned with that nickname → same Pokémon, "named".

## Open
- The game's nickname filter could, rarely, reject a random letter combination: then pick another purpose or edit a character (the check letter will flag it, so OverPoke simply won't recognise it).
- Searching by purpose isn't possible with plain letters (prefix search collides with species names); searching by ID prefix (e.g. `CWQ`) finds one Pokémon.
