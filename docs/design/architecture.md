# OverPoke: Architecture

## Decision: Kotlin shell + Rust core

Android's overlay, MediaProjection, foreground-service and notification APIs are Java/Kotlin-only, so a **thin Kotlin shell** is unavoidable. Everything that runs per frame, or is pure logic, lives in a **Rust core** called over JNI.

| Layer | Language | Why |
|---|---|---|
| Capture service, overlay bubble, notifications, settings UI | Kotlin (plain Views, no Compose in the service) | Required Android APIs. Plain Views keep the always-on service small (Compose adds ~10–20 MB RSS) |
| Frame pipeline: downscale, change detection, screen classifier | **Rust** | Works directly on the `ImageReader` buffer (zero-copy `DirectByteBuffer`), no GC churn, SIMD-friendly |
| Game logic: CP/HP/IV solver, PvP rank, nickname builder, reconciliation | **Rust** | Pure, unit-testable on the Mac, reusable in desktop tools |
| OCR (names, numbers, task text) | ML Kit Text Recognition, **bundled** model | Fully on-device, works without Play Services downloads. Adds ~11 MB to the APK but only uses memory while reading a screen. Its network permissions are stripped |
| Screen parsing (detail page → species/CP/HP/stardust/IVs) | **Rust** (`detail.rs`) | Pure functions over OCR lines, tested on the Mac with Apple-Vision OCR of real screenshots (`tools/ocr.swift`) |
| Storage | Android's built-in SQLite (`data/Db.kt`) | No library, versioned migrations, never drops user data |
| Viewer UI | Jetpack Compose (Activity only) | The capture service stays plain Views |

## Battery / memory strategy

1. **Capture small, then decide.** The VirtualDisplay renders at 2/3 resolution into an `ImageReader` (RGBA, 2 buffers, ~9 MB). Each frame is reduced in Rust to a 12×26 RGB thumbnail (~1 KB).
2. **OCR only when needed.** Text recognition runs once each time a Pokémon detail page settles (~80–180 ms on device, 1.7 s for the very first call while the model loads), never per frame.
3. **Adaptive frame rate.** ~1 fps when idle or on an unknown screen. Higher only on screens that need it (storage sweep). Identical thumbnails ⇒ skip all work.
4. **Classify before OCR.** A nearest-neighbour classifier over the thumbnail (templates built from labelled screenshots) costs microseconds. OCR only runs on stable, relevant screens, and only on cropped regions.
5. **No work when the game isn't in front.** Unknown/other-app frames are dropped after the classifier.

## Repo layout

```
core/                     Rust workspace
  overpoke-core/          lib: gamedata, ivcalc, thumb, classify
  overpoke-jni/           cdylib → libs/arm64-v8a/liboverpoke.so
  overpoke-tools/         CLI: build classifier templates, evaluate accuracy
android/                  Gradle project (app module)
docs/design/              design docs
```

## ToS guard rails (enforced in code review)
- No `AccessibilityService`, no `dispatchGesture`, no input injection of any kind.
- No network calls to Niantic/Scopely, no reading of game files or memory.
- Clipboard is written only after a user-visible action or explicit auto-copy setting; the user always pastes.
