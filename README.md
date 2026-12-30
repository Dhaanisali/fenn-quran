<p align="center">
  <img src="docs/banner.png" alt="Quran for Fenn: Read. Listen. Right on your notch.">
</p>

<p align="center">
  Read the Quran and listen ayah by ayah in Fenn's notch and taskbar.
  <br>
  <b>v2.1.1 · Native Rust · x64 Windows</b>
</p>

<p align="center">
  <a href="https://fenn.click/plugins/quran"><b>Get it in Fenn</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/Dhaanisali/fenn-quran/releases/latest"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md">What's new</a>
</p>

## New in 2.1.0: the manuscript look

Quran now looks like a page from an illuminated mushaf: deep emerald, gold frames and the eight-pointed star of Islamic ornament.

- **Framed panels** name each page, with the surah's Arabic name on the right.
- **Surah bands** replace the plain list: number in a star, English name and Arabic name.
- **Gold buttons** to continue reading, resume listening or play a whole surah.
- **A matching header while reciting**, one row tall so the ayahs keep their room.
- **Dropdowns** for font, text size, spacing, speed, repeat and sleep timer.
- **Simpler taskbar cards.** The popup and hover card no longer show the reciter's name.

## Why you'll like it

- **Beautiful Arabic.** All 114 surahs in the Uthmani script, drawn in a proper Arabic font.
- **Listen verse by verse.** Follow the highlighted ayah as it plays, including Yasser Al-Dosari on Tarteel QUL.
- **Understand as you read.** Translations right under each ayah.
- **Pick up where you left off.** Bookmarks, notes, favourites and Continue reading.
- **Light on memory.** The native Windows build streams audio as you listen.

## A quick look

<table>
  <tr>
    <td width="33%"><img src="docs/screenshots/page-home.png" alt="Home: a gold-framed panel for Al-Furqaan, quick-open surah bands and favourites"></td>
    <td width="33%"><img src="docs/screenshots/page-listening.png" alt="Listening mode: a progress ring, time bar and playback buttons"></td>
    <td width="33%" align="center"><img src="docs/screenshots/taskbar-popup-playing.png" alt="Taskbar popup while playing: the current ayah and playback buttons"></td>
  </tr>
  <tr>
    <td align="center">Home</td>
    <td align="center">Listen</td>
    <td align="center">On the taskbar</td>
  </tr>
</table>

## Install

Use **Fenn 0.7 on x64 Windows**. Download the **Windows plugin ZIP** from the [v2.1.1 release](https://github.com/Dhaanisali/fenn-quran/releases/tag/v2.1.1). Extract it and place `plugin.toml` and `fenn-quran.exe` together in `%APPDATA%\Fenn\plugins\quran`, then restart Fenn. Press **Ctrl+Alt+U** to open Quran.

Upgrading from an earlier version? Keep `%APPDATA%\Fenn\plugin-data\quran` so your settings, bookmarks, notes, and listening position carry over. If you used the old Yasser ad-Dussary entry, your selection, favourite, and resume position transfer to **Yasser Al-Dosari (Murattal)** on Tarteel QUL.

## Privacy

Settings, bookmarks, and notes are stored locally. The plugin contacts these services to load Quran content.

| What | Service |
|---|---|
| Surah list, Arabic text, translations, and search | AlQuran Cloud |
| Arabic text fallback and additional reciters | Quran.com |
| Additional translations | QuranEnc |
| Recitation streams | Islamic Network CDN, Quran.com, and Tarteel QUL |

<details>
<summary><b>More details</b>: features, more screenshots, build and tests</summary>

### Cache

Text, translations and lists are cached on disk, up to **10 MB** (the oldest
used files go first). Audio is never written to disk: each ayah streams while
it plays, and the next ayah opens ahead of time so recitation doesn't pause.
Settings → Storage shows the cache size and has **Clear cache** and an on/off
switch. Turning caching off clears the disk cache.

### More screenshots

**In the notch:** the ayah being recited in the pill, and a tile that opens the plugin.

| Pill while reciting | Tile | Tile while reciting |
|:---:|:---:|:---:|
| <img src="docs/screenshots/notch-pill.png" width="148" alt="Notch pill showing a progress ring and 25:3"> | <img src="docs/screenshots/notch-tile-idle.png" width="135" alt="Quran tile: Al-Furqaan, continue reading"> | <img src="docs/screenshots/notch-tile-playing.png" width="135" alt="Quran tile while playing"> |

**The plugin page:** search and surahs, and listening mode.

| Home | Reader | Listening |
|:---:|:---:|:---:|
| <img src="docs/screenshots/page-home.png" width="270" alt="Home: search, the Continue reading panel, gold buttons, quick open and favourites"> | <img src="docs/screenshots/page-reader.png" width="270" alt="Reader while reciting: the surah band and the ayahs, with the recited ayah in gold"> | <img src="docs/screenshots/page-listening.png" width="270" alt="Listening mode: the surah panel, time bar, Previous / Pause / Next, Stop and Read, and the current ayah"> |

**Settings:** Arabic font, text size and spacing as dropdowns, follow the
recitation, translations, reciter, speed, cache, and an About card.

<img src="docs/screenshots/page-settings.png" width="270" alt="Settings: the Reading card with font, text size and spacing dropdowns">

**On Fenn's taskbar:** the recited ayah, a preview on hover, and controls on click.

| Taskbar item and hover preview | Popup | Popup while reciting |
|:---:|:---:|:---:|
| <img src="docs/screenshots/taskbar-item-playing.png" width="99" alt="Taskbar item showing 25:2 Al-Furqaan"><br><br><img src="docs/screenshots/taskbar-preview.png" width="270" alt="Hover preview: surah, ayah and progress"> | <img src="docs/screenshots/taskbar-popup-idle.png" width="270" alt="Popup: continue reading, resume listening, open Quran"> | <img src="docs/screenshots/taskbar-popup-playing.png" width="270" alt="Popup while playing: the surah panel, current ayah, time bar and playback buttons"> |

### Features

- **Clear Arabic:** the Quran text is drawn in a proper Arabic font: Amiri Quran
  if it's installed, otherwise the best one available (Al Qalam, Amiri, Sakkal
  Majalla, Arabic Typesetting…). Choose it from the dropdown under Settings ›
  Reading, with a preview. Only fonts already on the computer are used.
- **Home:** search, a panel for where you left off, Continue reading and Resume
  listening, six quick-open surahs, your favourites and all 114 surahs.
- **Reading:** ayah cards with the Uthmani text, translation(s) and reference;
  the Bismillah shown as a heading; sajdah markers. Each surah opens with a
  framed panel (Meccan or Medinan, Arabic name, meaning, number of ayahs) with
  favourite and Play surah under it. Pages of 10 ayahs end with a progress card
  and even Previous/Next buttons; a "go to ayah" box, four Arabic text sizes and
  three spacing levels.
- **Colours:** panels and surah bands are emerald and gold in both of Fenn's
  themes. Switches, progress bars and playback buttons stay in Fenn's own colour.
- **Listening:** Reciters from AlQuran Cloud, Quran.com, and Tarteel QUL, with Mujawwad/Murattal where
  the provider states it. You can:
  - play a whole surah or start from any ayah, with play/pause, previous and next;
  - have the next ayah and the next surah follow on their own;
  - hear the Bismillah before each surah (except At-Tawbah);
  - change speed (0.75–1.5×) and volume;
  - repeat each ayah 2, 3, 5 times or forever, or loop a range of ayahs;
  - set a sleep timer (15/30/60 min or at the end of the surah).
- **Sync:** the ayah being recited is highlighted, and the reading page follows
  it. Page ahead, jump or open another surah and it leaves you there; press play
  to come back. Listening mode shows the current ayah large, with the next ones under
  it. Sync is exact because each ayah is its own audio file.
- **Mini-player** at the top of every page: Play/Pause inside a ring that fills as
  the ayah plays, the surah and ayah ("Ayah 4 of 227 · reciter"), the reference on a
  pill and the surah's Arabic name. A **tile** shows what's playing; the square
  tile has the ring, Play/Pause, Previous and Next in a 2×2 grid.
- **Read along:** while a surah plays, Home's card turns into *Read along* and its
  Read button (and the tile's and taskbar's) opens the ayah being recited.
- **Taskbar item** on Fenn's taskbar: the recited ayah with a ring; hover for a
  preview, click for a popup with a surah progress ring, the current ayah, a time
  bar, Previous / Play-Pause / Next, and Stop and Open; right-click for a menu.
  It appears after Fenn is restarted once.
- **Notch pill:** while reciting, the pill can show a ring with the ayah
  reference. Both can be turned off under Settings.
- **Translations:** pick up to 4 from English, Tamil, Urdu, Malayalam, Hindi,
  Indonesian, Bengali, Turkish, French and Malay, using the editions that
  AlQuran Cloud and [QuranEnc.com](https://quranenc.com) currently publish. QuranEnc
  ones show their footnotes and version number, and search does not cover them.
- **Saved:** bookmarks with personal notes, favourite surahs and reciters,
  last-read position, resume listening, recently read and played, and a
  timeline.
- **Search:** surah names (English, meaning or Arabic), references such as
  `36` or `2:255`, Arabic words (searched without diacritics) and words in your
  first chosen translation.
- **Keyboard** (reading and listening modes): Space play/pause, Right/Left
  next/previous ayah, B bookmark, Escape back. **Ctrl+Alt+U** opens the plugin.

### Build and test

Install the stable Rust MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK.

```powershell
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
cargo build --release --locked
node tests/protocol.cjs
```

The release executable is at `target/release/fenn-quran.exe`. Node.js runs the protocol checks. The tests cover Quran.com ayah mapping and Fenn interactions including reader navigation, legacy settings and saved data, notes, tile sizes, and taskbar controls.

### Memory

Plugin working set measured on the same Windows PC using a cached Arabic and English reader page, then streaming Al-Baqarah 2:255. The Python baseline used EveryAyah. The Rust build used Tarteel QUL.

| Scenario | Python v1.5.3 | Rust v2.0.3 |
|---|---:|---:|
| Startup idle | 26.75 MiB | 6.35 MiB |
| Reader | 34.87 MiB | 16.75 MiB |
| Streaming | 51.87 MiB | 33.31 MiB |

</details>

## Credits

Made by **Dhaanis Ali**.

Enjoying it? Please leave a review in Fenn's **Plugins** tab. It helps others find
the plugin.

## Licence

MIT. See [LICENSE](LICENSE) and the [notice for Quran text, translations, and audio](NOTICE.md).
