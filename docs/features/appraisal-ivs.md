# Exact IVs from the appraisal bars

Code: `core/overpoke-core/src/appraisal.rs`, `detail.rs` (`resolve_prefer`), `core/overpoke-jni/src/query.rs`
(`scan_screen`), `CaptureService.barsStillFilling`, `PokemonStore.save`.

## Reading the bars

- A bar's IV is the **median over all its pixel rows**. Pop-ups ("Catch 75 Pokémon") can touch the
  bottom rows with a grey edge that looks like unfilled bar; that only affects a few rows.
- The three bars have the same length on screen. If the measured lengths differ by more than 8%, one
  is partly covered and nothing is read.

## The CP decides

- The bars fill up as an animation, so a frame can show any in-between value. Bars that don't fit the
  CP and HP are rejected (`barsRejected`) and the page is read again, up to five times.
- The CP is only ignored when it is hidden, or when the digits read are a shorter part of the real CP
  ("257" for 2547, behind Alolan Exeggutor's neck). Ignoring it on any mismatch made half-filled bars
  count as exact IVs.
- Three equal bars always need a second read that agrees. They can fit the CP by chance (a Trapinch
  showed 7/7/7 while filling up to 13/10/13), and the bars are too small for the screen to count as moving.

## When the name and the saved IVs disagree

A verified OverPoke name normally wins over the saved IVs. The exception: the page rejects the name's
IVs and the saved ones are among those that fit it (`fittingIvs`). Then the name was made from a
misread appraisal, so the saved IVs stay and the corrected name is offered.

## Vivillon patterns

An icon unlike every learned one is reported as "new pattern?" (`NP`). OverPoke learns an icon when a
Scatterbug or Spewpa is nicknamed after its pattern ("Elegant") and its page is opened. Icons are not
shipped with the app: audit pictures are JPEGs, whose colours differ too much from the live screen
(0.45 for the same pattern, where 0.2 counts as a match).
