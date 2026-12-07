<p align="left">
  <img src="assets/icon.svg" width="56" height="56" alt="Synapse icon" align="left" style="margin-right: 14px;" />
</p>

# SYNAPSE // Audio Player & Auto-DJ Workstation

<br clear="left"/>
<img width="1280" height="800" alt="image" src="https://github.com/user-attachments/assets/e5212197-8697-47d2-906f-5a312a9b8900" />

Native desktop music player and hands-free Auto-DJ workstation built with **Rust**, **GPUI**, and the **Synapse C++ DSP Audio Engine**.

## Highlights

- **Native GPU UI:** Rust + GPUI (via [GPUI Kit](https://gpui-kit.com)) — direct GPU rendering, no webview, no Electron.
- **Style-Based Auto-DJ Mixes:** Automatically classifies your local library into curated style cards (Techno, Rap, Electronics, Drum & Bass, Phonk, Rock, Pop, Chill) using tag + acoustic-centroid matching and plans harmonic Camelot/BPM sets.
- **Beatlocked Dual-Deck Mixing:** Real-time Master-Sync BPM glide + Beatlock PLL, 24 dB/oct Linkwitz-Riley full-kill bass swap, post-Drop-1 breakdown/drop phrase alignment, loudness normalization (-14 dB target), and lock-free background track preloading for zero-hitch transitions.
- **GPU 3-Band Waveforms:** Anti-aliased 60 FPS `PathBuilder` dual-track scrolling waveforms with synchronized tempo-scaled beatgrids and toggleable visibility in Settings.
- **Minimized Power-Saving Mode:** Automatically drops to a 10 Hz audio-only ticker when minimized (zero FFT, zero waveform sampling, zero UI redraws) while keeping Auto-DJ transitions active.
- **Studio DSP & 10-Band Equalizer:** Real-time peaking biquad EQ, peak limiter/maximizer, stereo widener, reverb, bass enhancer, and treble exciter.
- **64-Band Visualizer:** Live FFT spectrum with logarithmic binning, pink-noise tilt compensation, and falling peak dots.
- **Local Library:** Instant filtering, artist browsing, playlists, and search backed by SQLite.

## Architecture

Synapse is split into clean layers:

- **Frontend & UI (`src/ui/`):** Single GPUI `AppState` entity driving library, wave, DJ mixes, artists, equalizer, and settings views through `gpui-kit`.
- **Auto-DJ Planner (`src/mix/`):** Style profiles, hybrid tag + acoustic-centroid library classifier, and harmonic/BPM mix queue planner.
- **Application Core (`src/state/`, `src/library/`):** Safe Rust managing playback state, queue/history, SQLite persistence, background scanning, and tag/cover extraction via [Lofty](https://github.com/Serial-ATA/lofty-rs).
- **DSP Audio Engine (`src/audio/`):** Safe Rust wrapper over the modular C++17 core in [synapse-audio-engine](https://github.com/T58574/synapse-audio-engine).

```text
src/
├── main.rs            # application + assets bootstrap
├── ui/                # GPUI layer
│   ├── state.rs       # AppState: library, playback, Auto-DJ ticker, power-saving
│   ├── model.rs       # View enum, Playback mirror, async UiMsg
│   ├── theme.rs       # dark palette + bundled fonts
│   ├── format.rs      # duration formatting helpers
│   ├── artists.rs     # artist aggregation
│   ├── shuffle.rs     # cycle-free shuffle deck
│   └── views/         # shell, library, mixes (GPU waves), player, equalizer, settings
├── mix/               # Auto-DJ style profiles, classifier, harmonic planner
├── state/             # PlayerState, dual-deck slots, queue, history
├── library/           # SQLite DB, scanner, metadata extraction
└── audio/             # safe FFI wrapper over synapse-audio-engine
scripts/
└── build-release.ps1  # Windows helper: graceful close, test, release build, relaunch
```

## Building & Running

### Requirements

- [Rust & Cargo](https://rustup.rs/) (stable, edition 2021)
- C++17 compatible compiler (MSVC on Windows, GCC/Clang on Linux/macOS)

### Build Commands

```bash
# Build release binary
cargo build --release

# Run application
cargo run --release

# Type-check everything
cargo check --all-targets

# Lint
cargo clippy --all-targets -- -D warnings

# Run unit tests (single-threaded because tests share the global audio device)
cargo test --bin synapse -- --test-threads=1
```

On Windows, you can also use the helper script to gracefully close a running `synapse.exe`, run tests, build `--release`, and relaunch:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-release.ps1 -Test
```

## Dependency Pins

`gpui` on crates.io is stale (`0.2.x`) and type-incompatible with the current GPUI
stack. Synapse depends on `gpui-kit` only and imports GPUI through its re-export:

```toml
gpui-kit = "=0.9.0"   # pins gpui-pre 0.3.11, gpui-component 0.9
```

`Cargo.lock` is committed.

## License

MIT
