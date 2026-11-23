# OverPoke

A personal Pokémon GO companion for Android, in the spirit of Poke Genie: an overlay that reads your
own screen, plus an offline viewer for everything it learns (Pokémon, IVs, friends, research, items…).

**Play-safe by design**: it only reads pixels you choose to share, never taps or types in the game,
has no network permission, no accessibility service and no root. See [docs/tos-compliance.md](docs/tos-compliance.md);
the build fails if any of that is ever violated (`scripts/tos-check.sh`).

## Layout
- `core/`: Rust: IV/CP maths, PvP ranks, damage, type chart, screen classifier, detail-page parser, game data
- `android/`: Kotlin app: capture service + overlay, ML Kit OCR, SQLite database, Compose viewer
- `docs/design/`: designs and the screen catalogue built from real screenshots
- `scripts/`: native build, ToS check, game-data refresh · `tools/ocr.swift`: Mac OCR for test fixtures

## Build
```sh
cd android && ./gradlew assembleRelease     # also builds the Rust core (needs cargo-ndk + NDK)
adb install -r app/build/outputs/apk/release/app-release.apk
cd core && cargo test                       # Rust tests, incl. real-screenshot fixtures
```

Game data: [PvPoke](https://github.com/pvpoke/pvpoke) (MIT) and the PokeMiners game-master dump.
Not affiliated with Niantic, Scopely, Nintendo or The Pokémon Company.
