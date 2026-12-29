<p align="left">
  <img src="assets/icon.svg" width="56" height="56" alt="Synapse icon" align="left" style="margin-right: 14px;" />
</p>

# SYNAPSE

<br clear="left"/>
<img width="1280" height="800" alt="Synapse desktop player" src="https://github.com/user-attachments/assets/e5212197-8697-47d2-906f-5a312a9b8900" />

Native desktop music player and Auto-DJ app written in Rust with GPUI ([gpui-kit](https://gpui-kit.com)) and the C++17 [synapse-audio-engine](https://github.com/T58574/synapse-audio-engine). No Electron, no webview.

## What it does

Synapse indexes a local music folder into SQLite (`~/.synapse/library.db`) and plays tracks across two decks. Search stays pinned in the Library, Wave, and Artists headers with an 85 ms debounce, matching multiple tokens across title, artist, Camelot key, and BPM. Click any column header (`Название`, `Артист`, `BPM`, `Тон`, `Время`) to sort, or click `Дубли` to list tracks sharing the same artist, title, and duration (within 2 seconds). Click a row to play it, hold `Shift` to select a range (or `Ctrl`/`Cmd` to toggle individual rows), and remove tracks either one at a time via the trash button on the right or in bulk with the toolbar button or `Delete`. Every deletion opens a confirmation modal first. Confirming inside the library unloads any matching deck handle via `unload_track`, removes the file from disk, clears database and playlist rows, schedules SQLite `VACUUM` in the background when freed pages exceed 10%, and drops in-memory caches; confirming inside a playlist only removes that playlist entry.

In DJ Mixes mode, tracks are grouped into style cards (Techno, Rap, Electronics, Drum & Bass, Phonk, Rock, Pop, Chill) by tag and acoustic features (energy, bass ratio, brightness, percussiveness). The planner orders queues by Camelot key and BPM, then crossfades with BPM sync, beatlock PLL, 24 dB/oct Linkwitz-Riley bass swap, phrase alignment after Drop 1, and -14 dB loudness normalization. The next queued track preloads into the idle deck in the background.

While DJ Mixes is visible, Synapse draws dual scrolling 3-band waveforms with tempo-scaled beatgrids (can be turned off in Settings). Minimizing the window switches the ticker to 10 Hz audio-only mode so Auto-DJ keeps running without FFT, waveform sampling, or UI redraws.

The player card puts the track title, artist links, and BPM at the top, stretches cover art across the center, and keeps seek, transport, and volume controls along the bottom. The header includes a 64-band logarithmic FFT spectrum visualizer with peak hold. A 10-band peaking biquad EQ plus limiter, stereo widener, reverb, bass boost, and treble exciter run in real time inside the C++ DSP engine.

## Project layout

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | Application bootstrap and bundled assets |
| `src/ui/state.rs` | `AppState`: library, playback, selection, Auto-DJ ticker, power-saving |
| `src/ui/views/` | Shell, library table, artists, DJ mixes (waveforms), player card, EQ, settings |
| `src/ui/` | `model.rs`, `theme.rs`, `format.rs`, `artists.rs`, `shuffle.rs` |
| `src/mix/` | Style profiles, classifier, Camelot/BPM queue planner |
| `src/state/` | `PlayerState`, dual-deck slots, queue, history |
| `src/library/` | SQLite DB (`excluded_tracks`, playlists, settings), scanner, Lofty metadata |
| `src/audio/` | Safe Rust FFI wrapper over `synapse-audio-engine` |
| `scripts/build-release.ps1` | Windows helper: close running app, optional tests, release build, relaunch |

## Building and running

Requirements: stable Rust (edition 2021) and a C++17 compiler (MSVC on Windows, GCC or Clang on Linux/macOS).

```bash
cargo build --release
cargo run --release
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test --bin synapse -- --test-threads=1
```

Tests run single-threaded because they share the global audio device. On Windows, you can close any running `synapse.exe`, run tests, build release, and relaunch with one command:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-release.ps1 -Test
```

## Dependency pins

`gpui` on crates.io is stuck on `0.2.x` and does not match the current GPUI stack. Synapse imports GPUI through `gpui-kit` only:

```toml
gpui-kit = "=0.9.0"   # pins gpui-pre 0.3.11, gpui-component 0.9
```

`Cargo.lock` is committed.

## License

MIT
