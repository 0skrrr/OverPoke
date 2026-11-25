# OverPoke: Keeping Pokémon tags in sync

Status: implemented (2026-11-25). Everything comes from reading the screen. OverPoke never
opens, taps or searches anything itself.

## Where tags are read
| Screen | What it tells OverPoke |
|---|---|
| Pokémon detail page | That Pokémon's full tag set (only when the tag band between HP and weight is on screen; a scrolled page says nothing about tags) |
| "TAG 1 POKÉMON" sheet | Every tag, in the user's own order, ending with DONE. It opens whenever a tag is added, so new tags are always known first |
| Storage → Tags tab | Tag names in order (about 4 at a time) and "N Pokémon have this tag" |
| Storage search `#Tag`, or a tag tapped on the Tags tab | The result count in the header and the cards shown |

A plain search word (`legendary`) is one of the game's keywords, not the tag `#Legendary`, so only
`#` searches (and tags tapped on the Tags tab) count as tag searches.

## Reactions
- **Detail page:** tags no longer shown are removed and new ones added (logged as `+Tag −Tag`).
  Chips that aren't in the known tag list (badges like "Mega", "NEW RECORD", misreads) are ignored.
- **Tag search:** cards shown get the tag. Once every result has been identified (collected while
  scrolling, within 2 minutes), Pokémon that OverPoke thought had the tag but weren't shown lose it.
  0 results means nobody has it any more. If the game shows fewer than OverPoke has but not every
  card could be identified, the log asks the user to scroll through the results.
- **Deleted tag:** tag lists keep a fixed order, so if a tag used to sit between two tags that are
  now neighbours, it was deleted. If one new name sits exactly in its slot, it was renamed and the
  Pokémon keep the tag under the new name. Seen once, this is only noted. It's applied when seen again
  on a later visit (15 s or more after the first one), so a single misread line can't delete a tag.
- **Tag sheet cleanup:** saved tags that aren't on the sheet are fixed if they're a near-miss of a
  real tag, otherwise removed.

## Storage
`tag_list(tag, pos, last_seen)` (database v7) holds the order. `pokemon_tag` holds which Pokémon has
which tag. The game's own counts are kept as `counter` rows `tag:<name>`.
