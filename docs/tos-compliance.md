# OverPoke: Rules Compliance

Checked 2026-11-23 against:
- **Pokémon GO / Scopely Explore Terms of Service**, last modified 15 Jul 2026 (explore.scopely.com/legal/terms), §3 Cheating, §4 Licence, §6 Prohibited conduct
- **Player Guidelines** (help centre FAQ 1302), §4 "Play fair"
- **Violating the Terms of Service** (help centre FAQ 1307)

Re-check these pages whenever they change. If a rule below starts to conflict with the text, the feature goes, not the rule.

## What the rules forbid, and where OverPoke stands

| Rule (paraphrased, see the source for exact wording) | OverPoke | Status |
|---|---|---|
| Modified or unofficial software; emulators (§3.1, 1302, 1307) | Official, unmodified game on a real phone. OverPoke is a separate app; it never patches, hooks or repackages the game | ✅ |
| Accessing clients or backends in an unauthorised way, incl. third-party add-ons (1307, §6) | No network access at all (no `INTERNET` permission). Never talks to Scopely/Niantic servers, never reads game memory or files | ✅ |
| Automation software, bots (§6) | **No input of any kind** into the game: no AccessibilityService, no gestures, no taps, no auto-paste. The user does every action | ✅ enforced by `scripts/tos-check.sh` |
| GPS spoofing (§3.1, 1302) | No location features at all | ✅ |
| Multiple or shared accounts (§3.1, 1302) | Single user, no account handling | ✅ |
| Reverse-engineering / decompiling the app (§4, §6) | We don't. We use public community data files (see grey area 3) | ✅ / ⚠ |
| Rooted / jailbroken devices unsupported (§3.4) | OverPoke needs no root and must never ask for it | ✅ |
| Buying/selling accounts or items (1302) | Never | ✅ |
| **Extract, scrape or index the Services or Content (incl. information about users or gameplay)** (§6) | OverPoke reads your *own* screen for your *own* records. Not named in the rules, but closest to this clause | ⚠ grey area 1 |
| **Collect/store/share other users' personal info without permission** (§6) | Friends tracker stores friends' trainer names | ⚠ grey area 2 |
| Use, display, mirror or frame the Services (§6) | Small overlay bubble; capture stays on the device, nothing is shown elsewhere | ⚠ low |

**Nothing in the rules explicitly names screen-reading / OCR overlay apps or IV calculators.** They also don't approve them. Apps like Poke Genie and Calcy IV have worked this way since 2016 with very large user bases and no known bans for using them. That is evidence, not a guarantee: the rules let Scopely act "at our sole discretion … without notice".

## Grey areas and how we handle them

1. **Screen reading (§6 "extract, scrape, or index").** Mitigations: only the user's own screen, only with Android's capture consent each session, processed on-device, never uploaded, never published. The app has no internet permission, so it *cannot* send anything anywhere.
2. **Friends' data (§6 personal information).** Decision (2026-11-23): keep the friends tracker, because viewing your own saved data outside the game is a core goal. Mitigations: stays local on your phone, never exported, synced or shared. No feature will ever publish or share friend data. Users can wipe it at any time.
3. **Game data (PvPoke + PokeMiners game-master dump).** We don't datamine; we use files other people published. The game can't see which data an offline app uses, so there's no ban risk here. It's an IP / licence question, not a cheating one. PvPoke is MIT-licensed.
4. **Live battle matchups.** Decision (2026-11-28, the user's choice after being told the risk): during a trainer or Team GO Rocket battle, the bubble ranks the user's 3 Pokémon against the opponent on screen (1-v-1 simulation from the visible species and CP). This used to be on the "will not build" list as the closest thing to an unfair advantage; it is still not named in the rules. Mitigations: it reads only what the battle screen shows anyone (no hidden state, no opponent energy or move timers, no reading of the game's memory or network), it never taps or types, and it can be turned off (Capture → Battles). It is the riskiest feature in OverPoke.
5. **Gym and raid counters.** Decision (2026-11-30, the user's request): on a rival gym's screens (VS, "NEXT UP", the battle) and on a raid boss screen or lobby, the bubble shows the best 6 Pokémon from the user's storage against the defender or boss on screen (raid damage model), and copies a CP search for them once per new opponent. This is what raid-counter websites give, worked out from the visible species and CP. Same mitigations as 4: visible text only, the user pastes the search themselves, no taps or typing, and the Battles switch turns it off.

## Features we will NOT build (even if technically "read-only")

- Anything that taps, swipes, types or pastes into the game (incl. auto-catch, auto-spin, auto-transfer, auto-rename). Use the official **Explorer Gadget** / GO Plus devices for automation.
- **Hidden-state battle assistance** (e.g. opponent energy/move-timing counters, charged-move predictions). The live matchup ranking (grey area 4) uses only the visible species and CP; anything that tracks the opponent's energy or times their moves stays off-limits.
- Maps/scanners of wild spawns, raids or other players.
- Anything that reads other players' data beyond what the user's own screens show them.
- Cloud sync, sharing or export of friends' data.
- Root, Xposed/LSPosed, virtual-space or "dual app" tricks.

## Libraries that try to add network access

Google ML Kit (on-device text recognition) merges `INTERNET` and `ACCESS_NETWORK_STATE` into the app for usage logging. OverPoke strips both (`tools:node="remove"` in the manifest), so the OCR runs fully offline and nothing is reported anywhere. The build re-checks the **final APK's** permissions (`aapt2 dump permissions`) and fails if any forbidden permission comes back.

## How this is enforced in code

`scripts/tos-check.sh` runs before every Android build (Gradle `preBuild`), and again on the finished release APK, and **fails the build** if the app:
- requests `INTERNET`, accessibility, `QUERY_ALL_PACKAGES`, input injection or location permissions;
- declares an AccessibilityService;
- contains gesture/input-injection APIs (`dispatchGesture`, `injectInputEvent`, `Instrumentation`, `performAction`, `input tap`/`input swipe` shell calls).
