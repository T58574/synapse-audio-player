# ALT PROJECT JOURNAL: Synapse

- **last_updated**: 2026-12-29
- **scope**: Native desktop audio player and Auto-DJ app (Rust + GPUI + C++ DSP)
- **owner**: User & Alt

## Current state

Stack: Rust 2021, `gpui-kit = "=0.9.0"` (pins `gpui-pre 0.3.11`), `synapse-audio-engine` (C++17 DSP via git), SQLite (`rusqlite 0.31`, bundled), Lofty `0.21`.

Implemented features:
- Dual-deck playback with Auto-DJ style mixes (BPM sync, beatlock PLL, Linkwitz-Riley bass swap, loudness normalization, background preload).
- 10-band peaking biquad EQ and 5-stage DSP (limiter, stereo width, reverb, bass boost, treble).
- 64-band logarithmic FFT spectrum visualizer with peak hold.
- Persistent search input in Library, Wave, and Artists views (removed sidebar Search toggle button).
- Per-row trash button in the rightmost track table column and `Shift`/`Ctrl` (`Cmd`) multi-select with toolbar delete bar, `Delete`/`Backspace` shortcut, and centered confirmation modal.
- Confirmed library deletion removes files from disk, purges rows from `tracks` (including `waveform_blob`), `playlist_tracks`, and `excluded_tracks`, checkpoints WAL, and runs SQLite `VACUUM` + `shrink_memory`. Removing inside a playlist only edits that playlist.
- Large-library optimizations for 4,000+ tracks: metadata-only SQLite load (`get_all_tracks_meta`, skips waveform BLOBs), `idx_tracks_artist_title` index, single-query scan cache index (`get_track_cache_index` via `scan_directory_fast`) with safe orphan pruning, debounced multi-token search across title/artist/key/BPM, sortable column headers, duplicate detector, 64-entry cover LRU cache, `failed_preloads` retry guard, async background `compact_if_needed(0.1)` (`VACUUM` only above 10% freelist), `artist_detail_indices` and `Rc` virtual-list item-size caches, deferred `combined_hint` allocation in style classification, async Camelot-bucketed `plan_mix_queue` (>256 tracks), and `sort_by_cached_key` in artist aggregation.
- Active deck unloading via `unload_track(slot)` in `synapse-audio-engine` (`b1eb285`), releasing `ma_decoder` handles before removing files on Windows.
- `play_artist` now queues only the selected artist's tracks (shuffled or ordered) instead of rebuilding the global shuffle deck.
- Redesigned player card: compact title at top with artist links and BPM, large cover art filling the middle, seek/transport/volume at bottom.
- Keyboard shortcuts: `Space` (play/pause), `Left`/`Right` (seek +-5s), `Up`/`Down` (volume +-5%), `M` (mute), `N`/`J` (next), `P`/`K` (prev), `S` (shuffle), `R` (repeat), `Q` (queue), `E` (EQ), `Delete`/`Backspace` (delete selected tracks), `Esc` (clear search or selection, close panels, go back).
- Daily rotating logger (`~/.synapse/logs`) with 7-day retention.
- Minimized power-saving mode drops the ticker to 10 Hz audio-only mode.

## Active decisions

- **2026-11-10**: Keep `docs/ALT_JOURNAL.md` as the only project journal in the repo.
- **2026-11-10**: Import GPUI only through `gpui-kit` re-exports (`use gpui_kit::*;`).
- **2026-12-29**: Require explicit confirmation click before any track removal; library deletion calls `unload_track(slot)`, purges files from disk, and runs `compact_if_needed(0.1)` on a blocking worker.

## Risks and mitigations

- Global keyboard shortcuts can conflict with typing in the search field. `handle_key_down` checks `search_input.focus_handle(cx).is_focused(window)` first and only lets `Escape` clear the query and return focus.
- Deleting tracks during playback can leave stale deck or preload state. `delete_tracks` pauses both slots if the active track was removed, clears matching deck/preload/queue/history entries, and resets live waveform state.
- Missing files on disk could cause an infinite skip loop. `play_next` caps skip attempts at `queue.len() + filtered.len()`.

## Config and environment

- Targets: Windows (MSVC), Linux (ALSA/Pulse/PipeWire, X11/Wayland), macOS (CoreAudio).
- Local state: `~/.synapse/` (`library.db`, `logs/synapse-YYYY-MM-DD.log`).
- Log level overrides: `SYNAPSE_LOG` or `RUST_LOG` (`trace`, `debug`, `info`, `warn`, `error`).
