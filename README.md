# Quran for Fenn — Rust v2.0.3

A native x64 Windows port of [Dhaanisali/fenn-quran](https://github.com/Dhaanisali/fenn-quran), based on upstream v1.5.3 at commit `cd59e6f3d8696c8ec96a27e6911a51dfb3516a73`.

The Rust release uses the v1.5.3 Fenn layouts, including the reader, listening controls, settings, and notch and taskbar surfaces.

## Install

Use Fenn 0.7 on x64 Windows. Keep `plugin.toml` and `fenn-quran.exe` together at the root of the plugin folder. To replace a previous installation, back up the old plugin folder, copy those two files into `%APPDATA%\Fenn\plugins\quran`, and restart Fenn. Leave `%APPDATA%\Fenn\plugin-data\quran` in place so settings, bookmarks, notes, and caches carry over.

The executable is ready to run. The included Rust source and development scripts are for rebuilding and verification. **Ctrl+Alt+U** opens the Quran plugin through Fenn.

## Features

- Uthmani Arabic with Windows font shaping, selectable installed Arabic fonts, text size and spacing, ayah pagination, search, and translations with QuranEnc footnotes and attribution.
- Verse-by-verse recitation with AlQuran Cloud, Quran.com, and Tarteel QUL. The current verse is highlighted. Playback supports skip, volume, speed, repeat, range loops, Bismillah, follow, and sleep timers.
- Saved bookmarks with notes, favourites, continue reading, resume listening, and recent activity. The notch tile, playing badge, taskbar preview, and popup use the same player.
- Cached text and metadata with the same 10 MiB disk limit. The plugin streams audio through Windows MCI and does not save audio files.

## Build

Install the stable Rust MSVC toolchain, Visual Studio C++ Build Tools, and Windows SDK. Run:

```powershell
cargo build --release --locked
```

Copy `target/release/fenn-quran.exe` next to `plugin.toml` when packaging or updating. To run the synthetic protocol regression test after building, use `node tests/protocol.cjs` from the source root. Node is only used by the development checks.

The release provides the Windows executable and Rust source. It is a local build, separate from the published Python release.

[Original Quran project](https://github.com/Dhaanisali/fenn-quran) · [Fenn plugin docs](https://fenn.click/docs)
