//! Single source of truth for the UI: library data, playback mirror,
//! DSP/settings state and every command the views can issue.

use crate::audio::{AudioDevice, AudioManager, DeckLiveStateC, DeckWaveformWindow, DspParams};
use crate::library::{
    extract_metadata, AudioMetadata, LibraryManager, PlaylistRecord, TrackRecord,
};
use crate::mix::{
    build_style_cards, classify_library, plan_mix_queue, profiles::profile_for, StyleCard, StyleId,
};
use crate::state::{PlayerState, TrackItem};

use super::artists::{self, ArtistCard};
use super::format;
use super::shuffle::ShuffleDeck;
use crate::diagnostics;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const COVER_CACHE_CAPACITY: usize = 64;
const SEARCH_DEBOUNCE_MS: u64 = 85;

const TICK_MIX_WAVES: Duration = Duration::from_millis(16);
const TICK_PLAYING: Duration = Duration::from_millis(33);
const TICK_MINIMIZED: Duration = Duration::from_millis(100);
const TICK_IDLE: Duration = Duration::from_millis(250);
pub const SPECTRUM_BANDS: usize = 64;

pub use super::model::{Playback, SortColumn, SortDir, UiMsg, View};

#[derive(Clone)]
pub enum TrackClickScope {
    Filtered,
    Artist(String),
}

#[derive(Clone)]
pub struct PendingDelete {
    pub paths: Vec<String>,
    pub display_label: String,
    pub playlist_name: Option<String>,
}

pub struct AppState {
    pub rt: tokio::runtime::Runtime,
    pub audio: AudioManager,
    pub library: LibraryManager,
    pub player: PlayerState,

    pub tracks: Vec<TrackRecord>,
    pub search_haystack: Vec<String>,
    pub filtered: Vec<usize>,
    pub track_item_sizes: Rc<Vec<Size<Pixels>>>,
    pub playlists: Vec<PlaylistRecord>,
    pub artists: Vec<ArtistCard>,
    pub artist_haystack: Vec<String>,
    pub filtered_artists: Vec<usize>,
    pub artist_item_sizes: Rc<Vec<Size<Pixels>>>,
    pub artist_detail_indices: Vec<usize>,
    pub style_cards: Vec<StyleCard>,
    pub active_mix_style: Option<StyleId>,
    mix_plan_inflight: Option<StyleId>,
    pub mix_bars: i32,
    pub show_mix_waves: bool,
    pub window_minimized: bool,
    pub window_active: bool,
    preload_inflight: Option<(usize, String)>,
    failed_preloads: HashSet<String>,
    cover_cache: VecDeque<(String, Option<Arc<Image>>)>,
    pub selected_playlist: Option<String>,
    pub search: String,
    search_seq: u64,
    pub search_input: Entity<InputState>,
    pub sort_column: Option<SortColumn>,
    pub sort_dir: SortDir,
    pub duplicates_only: bool,
    pub duplicate_paths: HashSet<String>,
    pub deck_live: [DeckLiveStateC; 2],
    pub deck_waveforms: [DeckWaveformWindow; 2],

    pub view: View,
    pub selected_artist: Option<String>,
    pub selected_tracks: HashSet<String>,
    pub selection_anchor: Option<String>,
    pub pending_delete: Option<PendingDelete>,
    pub gradient_index: usize,
    pub show_equalizer: bool,
    pub show_queue: bool,
    pub playback: Playback,
    pub playing_path: Option<String>,
    /// Cached toolbar text, rebuilt by `refresh_filter`.
    pub summary: String,
    /// Last operation result, shown under the library toolbar.
    pub status: String,

    pub volume: f32,
    pub shuffle: bool,
    pub shuffle_deck: ShuffleDeck,
    pub repeat: bool,
    pub automix: bool,
    pub crossfade: f64,
    pub visualizer: bool,

    pub devices: Vec<AudioDevice>,
    pub device_id: String,
    pub music_dir: String,

    pub eq: [f32; 10],
    pub dsp: DspParams,

    pub spectrum: [f32; SPECTRUM_BANDS],
    pub peaks: [f32; SPECTRUM_BANDS],
    peak_holds: [u8; SPECTRUM_BANDS],
    peak_velocity: [f32; SPECTRUM_BANDS],

    pending: Arc<Mutex<Vec<UiMsg>>>,
}

impl AppState {
    pub fn bootstrap(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_stack_size(1024 * 1024)
            .enable_all()
            .build()
            .expect("tokio runtime");

        let audio = AudioManager::new(44100, 2).expect("audio engine");
        let db = crate::library::LibraryDb::open_default().expect("library db");
        let library = LibraryManager::new(db, Some(audio.clone()));
        let player = PlayerState::new(audio.clone());

        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Поиск по названию, артисту, тону или BPM"));
        cx.subscribe(
            &search_input,
            |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.search_input.read(cx).value().to_string();
                    this.search_seq = this.search_seq.wrapping_add(1);
                    if text.trim().is_empty() {
                        this.set_search(text);
                        cx.notify();
                    } else {
                        let seq = this.search_seq;
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(SEARCH_DEBOUNCE_MS))
                                .await;
                            let _ = this.update(cx, |state, cx| {
                                if state.search_seq == seq {
                                    state.set_search(text);
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                    }
                }
            },
        )
        .detach();

        let mut tracks = library.get_all_tracks_meta().unwrap_or_default();
        tracks.shrink_to_fit();
        library.shrink_memory();

        let search_haystack = build_search_haystack(&tracks);
        let playlists = library.get_playlists().unwrap_or_default();
        let artists = artists::build_artist_cards(&tracks);
        let artist_haystack = build_artist_haystack(&artists);
        let filtered_artists: Vec<usize> = (0..artists.len()).collect();
        let artist_item_sizes = Rc::new(vec![size(px(0.), px(42.)); filtered_artists.len()]);
        let style_cards = build_style_cards(&tracks);
        let filtered: Vec<usize> = (0..tracks.len()).collect();
        let track_item_sizes = Rc::new(vec![size(px(0.), px(38.)); filtered.len()]);
        let devices = audio.get_audio_devices();

        let setting = |key: &str| library.get_setting(key).ok().flatten();
        let volume = setting("volume")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.8);
        let crossfade = setting("crossfade")
            .and_then(|v| v.parse().ok())
            .unwrap_or(4.0);
        let automix = setting("automix").map(|v| v == "true").unwrap_or(false);
        let visualizer = setting("visualizer").map(|v| v == "true").unwrap_or(true);
        let show_mix_waves = setting("show_mix_waves").map(|v| v == "true").unwrap_or(true);
        let device_id = setting("device").unwrap_or_else(|| {
            devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.id.clone())
                .unwrap_or_default()
        });
        let music_dir = setting("music_dir").unwrap_or_else(default_music_dir);

        let mut state = Self {
            rt,
            audio,
            library,
            player,
            tracks,
            search_haystack,
            filtered,
            track_item_sizes,
            playlists,
            artists,
            artist_haystack,
            filtered_artists,
            artist_item_sizes,
            artist_detail_indices: Vec::new(),
            style_cards,
            active_mix_style: None,
            mix_plan_inflight: None,
            mix_bars: 8,
            show_mix_waves,
            window_minimized: false,
            window_active: window.is_window_active(),
            preload_inflight: None,
            failed_preloads: HashSet::new(),
            cover_cache: VecDeque::new(),
            selected_playlist: None,
            search: String::new(),
            search_seq: 0,
            search_input,
            sort_column: None,
            sort_dir: SortDir::Asc,
            duplicates_only: false,
            duplicate_paths: HashSet::new(),
            deck_live: [DeckLiveStateC::default(), DeckLiveStateC::default()],
            deck_waveforms: [DeckWaveformWindow::default(), DeckWaveformWindow::default()],
            view: View::Library,
            selected_artist: None,
            selected_tracks: HashSet::new(),
            selection_anchor: None,
            pending_delete: None,
            gradient_index: super::theme::random_gradient_index(None),
            show_equalizer: false,
            show_queue: false,
            playback: Playback::default(),
            playing_path: None,
            summary: String::new(),
            status: String::new(),
            volume,
            shuffle: false,
            shuffle_deck: ShuffleDeck::new(),
            repeat: false,
            automix,
            crossfade,
            visualizer,
            devices,
            device_id,
            music_dir,
            eq: [0.0; 10],
            dsp: DspParams::default(),
            spectrum: [0.0; SPECTRUM_BANDS],
            peaks: [0.0; SPECTRUM_BANDS],
            peak_holds: [0; SPECTRUM_BANDS],
            peak_velocity: [0.0; SPECTRUM_BANDS],
            pending: Arc::new(Mutex::new(Vec::new())),
        };

        state.player.set_volume(state.volume);
        state.player.set_crossfade(state.crossfade);
        state.player.set_automix(state.automix);
        state.audio.set_automix_bars(state.mix_bars);
        state.apply_eq();
        state.apply_dsp();
        state.refresh_filter();

        state.scan_default();

        cx.observe_window_bounds(window, |this: &mut Self, window, cx| {
            let vp = window.viewport_size();
            let minimized = f32::from(vp.width) <= 1.0 || f32::from(vp.height) <= 1.0;
            if this.window_minimized != minimized {
                this.window_minimized = minimized;
                if !minimized {
                    cx.notify();
                }
            }
        })
        .detach();

        cx.observe_window_activation(window, |this: &mut Self, window, cx| {
            let active = window.is_window_active();
            if this.window_active != active {
                this.window_active = active;
                if active {
                    cx.notify();
                }
            }
        })
        .detach();

        state.spawn_ticker(cx);
        state
    }

    // ---------------------------------------------------------------- ticker

    fn spawn_ticker(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            let delay = this
                .read_with(cx, |state: &Self, _| {
                    if !state.player.is_playing {
                        TICK_IDLE
                    } else if state.window_minimized {
                        TICK_MINIMIZED
                    } else if state.view == View::Mixes
                        && state.show_mix_waves
                        && state.window_active
                    {
                        TICK_MIX_WAVES
                    } else {
                        TICK_PLAYING
                    }
                })
                .unwrap_or(TICK_IDLE);
            cx.background_executor().timer(delay).await;
            let ok = this.update(cx, |state, cx| {
                if state.tick() && !state.window_minimized {
                    cx.notify();
                }
            });
            if ok.is_err() {
                break;
            }
        })
        .detach();
    }

    fn tick(&mut self) -> bool {
        let mut changed = self.drain_messages();

        if self.player.is_playing {
            let slot = self.player.active_slot;
            let position = self.audio.get_position(slot);
            if !self.window_minimized {
                if (position - self.playback.position).abs() > 0.02 {
                    self.playback.position = position;
                    changed = true;
                }

                if self.visualizer {
                    changed |= self.update_spectrum(slot);
                }
            } else {
                self.playback.position = position;
            }

            let active_live = self.audio.get_deck_live_state(slot);
            let other_slot = 1 - slot;
            let other_live = self.audio.get_deck_live_state(other_slot);
            self.deck_live[slot] = active_live;
            self.deck_live[other_slot] = other_live;

            let is_transitioning =
                active_live.mixer_state == 1 || active_live.mixer_state == 3;

            // Background-preload the next queued track into the idle deck so transitions never hitch
            if self.automix && !is_transitioning {
                self.preload_next_in_background();
            }

            // Update RGB scrolling waveforms only when window is visible in Mixes view
            if !self.window_minimized && self.view == View::Mixes && self.show_mix_waves {
                for d in 0..2 {
                    let live = self.deck_live[d];
                    if live.duration_sec > 0.0 {
                        let center = if live.is_playing != 0 {
                            live.position_sec
                        } else if live.drop_in_sec > 0.0 {
                            live.drop_in_sec
                        } else {
                            0.0
                        };
                        let eff_window = 8.0 * live.tempo_ratio.clamp(0.75, 1.35);
                        self.deck_waveforms[d] = self.audio.get_deck_waveform_window(
                            d,
                            center,
                            eff_window,
                            280,
                        );
                    }
                }
                changed = true;
            }

            let engine_playing = self.audio.is_playing(slot);
            let duration = self.playback.duration;
            let is_beat_sync_mix = self.automix
                && self
                    .active_mix_style
                    .map(|s| profile_for(s).beat_sync)
                    .unwrap_or(false);
            let effective_bpm = if active_live.bpm >= 50.0 {
                active_live.bpm
            } else {
                self.playback.bpm
            };
            let trigger_point = if is_beat_sync_mix && effective_bpm >= 50.0 {
                let beat_sec = 60.0 / effective_bpm;
                let auto_bars = if other_live.is_preloaded != 0
                    && other_live.drop_in_sec >= 8.0 * 4.0 * beat_sec
                {
                    16
                } else {
                    8
                };
                let mix_dur = (auto_bars as f64 * 4.0 * beat_sec).clamp(6.0, 40.0);
                let half_mix_dur = mix_dur * 0.5;
                let outro_phrase = active_live.outro_phrase_sec;
                if outro_phrase > duration * 0.25 && outro_phrase < duration - 2.0 {
                    // Align transition midpoint (bass-swap / incoming Drop 1) with Drop 2 after breakdown
                    (outro_phrase - half_mix_dur).max(duration * 0.18)
                } else {
                    let mix_out = self
                        .player
                        .current_track
                        .as_ref()
                        .map(|t| t.mix_out_sec)
                        .unwrap_or(0.0);
                    if mix_out > duration * 0.55 && mix_out < duration {
                        (mix_out - mix_dur).max(duration * 0.45)
                    } else {
                        (duration - mix_dur).max(duration * 0.5)
                    }
                }
            } else if self.automix {
                let threshold = self.crossfade.min(duration * 0.4).max(0.5);
                let mix_out = self
                    .player
                    .current_track
                    .as_ref()
                    .map(|t| t.mix_out_sec)
                    .unwrap_or(0.0);
                if mix_out > duration * 0.6 && mix_out < duration {
                    (mix_out - threshold).max(duration * 0.55)
                } else {
                    duration - threshold
                }
            } else {
                duration - 0.25
            };
            let at_end = !is_transitioning
                && ((duration > 0.0 && position >= trigger_point)
                    || (position > 0.5 && !engine_playing));
            if at_end {
                if self.repeat {
                    self.audio.seek(slot, 0.0);
                    self.audio.play(slot);
                } else {
                    self.play_next();
                }
                changed = true;
            }
        }

        changed
    }

    fn update_spectrum(&mut self, slot: usize) -> bool {
        let mut raw = [0.0f32; SPECTRUM_BANDS];
        self.audio.get_spectrum(slot, &mut raw);

        for (i, raw_value) in raw.iter().enumerate() {
            let value = raw_value.clamp(0.0, 1.0);
            if value >= self.spectrum[i] {
                self.spectrum[i] = value * 0.85 + self.spectrum[i] * 0.15;
            } else {
                self.spectrum[i] *= 0.82;
            }

            let bar = self.spectrum[i];
            if bar >= self.peaks[i] {
                self.peaks[i] = bar;
                self.peak_holds[i] = 5;
                self.peak_velocity[i] = 0.0;
            } else if self.peak_holds[i] > 0 {
                self.peak_holds[i] -= 1;
            } else {
                self.peak_velocity[i] += 0.007;
                self.peaks[i] = (self.peaks[i] - self.peak_velocity[i]).max(bar);
            }
        }
        true
    }

    fn drain_messages(&mut self) -> bool {
        let messages = {
            let mut queue = self.pending.lock().unwrap();
            std::mem::take(&mut *queue)
        };
        if messages.is_empty() {
            return false;
        }

        let mut changed = false;
        for message in messages {
            match message {
                UiMsg::LibraryChanged => {
                    self.reload_library();
                    self.status = format!("{} tracks indexed", self.tracks.len());
                    diagnostics::line(&format!("scan finished: {} tracks", self.tracks.len()));
                    changed = true;
                }
                UiMsg::ScanFailed(error) => {
                    self.status = format!("Scan failed: {error}");
                    diagnostics::line(&format!("scan failed: {error}"));
                    changed = true;
                }
                UiMsg::Cover { path, image } => {
                    self.cache_cover(&path, image.clone());
                    if self.playing_path.as_deref() == Some(path.as_str()) {
                        self.playback.cover = image;
                        changed = true;
                    }
                }
                UiMsg::FolderPicked(Some(dir)) => {
                    self.set_music_dir(dir);
                    changed = true;
                }
                UiMsg::FolderPicked(None) => {}
                UiMsg::TrackPreloaded { slot, track, ok } => {
                    if self
                        .preload_inflight
                        .as_ref()
                        .map(|(s, p)| *s == slot && p == &track.file_path)
                        .unwrap_or(false)
                    {
                        self.preload_inflight = None;
                    }
                    if ok {
                        self.failed_preloads.remove(&track.file_path);
                        if slot != self.player.active_slot {
                            self.player.preloaded_path[slot] = Some(track.file_path.clone());
                            self.player.deck_tracks[slot] = Some(track);
                            changed = true;
                        }
                    } else {
                        self.failed_preloads.insert(track.file_path.clone());
                        diagnostics::line(&format!(
                            "preload failed, skipping future retries: {}",
                            track.file_path
                        ));
                    }
                }
                UiMsg::MixPlanned {
                    style_id,
                    tracks,
                    start_now,
                } => {
                    if self.mix_plan_inflight == Some(style_id) {
                        self.mix_plan_inflight = None;
                    }
                    if self.active_mix_style != Some(style_id) {
                        continue;
                    }
                    let profile = profile_for(style_id);
                    if tracks.is_empty() {
                        if start_now {
                            self.status = format!("Нет треков для стиля «{}»", profile.title);
                            changed = true;
                        }
                        continue;
                    }
                    let count = tracks.len();
                    for item in tracks {
                        self.player.queue_track(item);
                    }
                    if start_now {
                        self.play_next();
                        self.status = format!(
                            "DJ-микс «{}» · {} треков · {}",
                            profile.title, count, profile.mix_label
                        );
                    }
                    changed = true;
                }
            }
        }
        changed
    }

    // --------------------------------------------------------------- library

    fn reload_library(&mut self) {
        let mut tracks = self.library.get_all_tracks_meta().unwrap_or_default();
        tracks.shrink_to_fit();
        self.library.shrink_memory();
        self.tracks = tracks;
        self.search_haystack = build_search_haystack(&self.tracks);
        self.playlists = self.library.get_playlists().unwrap_or_default();
        self.artists = artists::build_artist_cards(&self.tracks);
        self.artist_haystack = build_artist_haystack(&self.artists);
        self.style_cards = build_style_cards(&self.tracks);
        self.failed_preloads.clear();
        if self.duplicates_only {
            self.recompute_duplicates();
        }
        self.refresh_filter();
        self.refresh_artist_detail();
    }

    pub fn refresh_playlists(&mut self) {
        self.playlists = self.library.get_playlists().unwrap_or_default();
    }

    pub fn create_playlist(&mut self, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.status = "Playlist name cannot be empty".to_string();
            return false;
        }
        match self.library.create_playlist(trimmed) {
            Ok(_) => {
                self.refresh_playlists();
                self.select_playlist(Some(trimmed.to_string()));
                self.status = format!("Created playlist: {trimmed}");
                diagnostics::line(&format!("created playlist: {trimmed}"));
                true
            }
            Err(err) => {
                self.status = format!("Failed to create playlist: {err}");
                diagnostics::line(&format!("create playlist failed: {err}"));
                false
            }
        }
    }

    pub fn delete_playlist(&mut self, name: &str) -> bool {
        match self.library.delete_playlist(name) {
            Ok(_) => {
                if self.selected_playlist.as_deref() == Some(name) {
                    self.selected_playlist = None;
                }
                self.refresh_playlists();
                self.refresh_filter();
                self.status = format!("Deleted playlist: {name}");
                diagnostics::line(&format!("deleted playlist: {name}"));
                true
            }
            Err(err) => {
                self.status = format!("Failed to delete playlist: {err}");
                diagnostics::line(&format!("delete playlist failed: {err}"));
                false
            }
        }
    }

    pub fn add_track_to_playlist(&mut self, playlist_name: &str, track_path: &str) -> bool {
        match self.library.add_track_to_playlist(playlist_name, track_path) {
            Ok(_) => {
                self.refresh_playlists();
                self.refresh_filter();
                self.status = format!("Added track to {playlist_name}");
                diagnostics::line(&format!("added track {track_path} to {playlist_name}"));
                true
            }
            Err(err) => {
                self.status = format!("Failed to add track to playlist: {err}");
                diagnostics::line(&format!("add track failed: {err}"));
                false
            }
        }
    }

    pub fn remove_track_from_playlist(&mut self, playlist_name: &str, track_path: &str) -> bool {
        match self.library.remove_track_from_playlist(playlist_name, track_path) {
            Ok(_) => {
                self.selected_tracks.remove(track_path);
                self.refresh_playlists();
                self.refresh_filter();
                self.status = format!("Removed track from {playlist_name}");
                diagnostics::line(&format!("removed track {track_path} from {playlist_name}"));
                true
            }
            Err(err) => {
                self.status = format!("Failed to remove track from playlist: {err}");
                diagnostics::line(&format!("remove track failed: {err}"));
                false
            }
        }
    }

    pub fn remove_tracks_from_playlist(&mut self, playlist_name: &str, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let mut removed = 0usize;
        for path in paths {
            if self
                .library
                .remove_track_from_playlist(playlist_name, path)
                .is_ok()
            {
                self.selected_tracks.remove(path);
                removed += 1;
            }
        }
        if self
            .selection_anchor
            .as_ref()
            .map(|a| paths.iter().any(|p| p == a))
            .unwrap_or(false)
        {
            self.selection_anchor = None;
        }
        self.refresh_playlists();
        self.refresh_filter();
        self.status = format!("Удалено из плейлиста «{playlist_name}»: {removed}");
        diagnostics::line(&format!(
            "removed {removed} tracks from playlist {playlist_name}"
        ));
    }

    pub fn request_delete_single(&mut self, path: String, playlist_name: Option<String>) {
        let label = self
            .tracks
            .iter()
            .find(|t| t.file_path == path)
            .map(|t| format!("{} - {}", t.artist, t.title))
            .unwrap_or_else(|| path.clone());
        self.pending_delete = Some(PendingDelete {
            paths: vec![path],
            display_label: label,
            playlist_name,
        });
    }

    pub fn request_delete_selected(&mut self) {
        if self.selected_tracks.is_empty() {
            return;
        }
        let paths: Vec<String> = self.selected_tracks.iter().cloned().collect();
        let playlist_name = if self.view == View::Library {
            self.selected_playlist.clone()
        } else {
            None
        };
        let display_label = if paths.len() == 1 {
            let p = &paths[0];
            self.tracks
                .iter()
                .find(|t| &t.file_path == p)
                .map(|t| format!("{} - {}", t.artist, t.title))
                .unwrap_or_else(|| p.clone())
        } else {
            format!("{} треков", paths.len())
        };
        self.pending_delete = Some(PendingDelete {
            paths,
            display_label,
            playlist_name,
        });
    }

    pub fn cancel_pending_delete(&mut self) {
        self.pending_delete = None;
    }

    pub fn confirm_pending_delete(&mut self) {
        let Some(pending) = self.pending_delete.take() else {
            return;
        };
        if let Some(playlist_name) = pending.playlist_name {
            self.remove_tracks_from_playlist(&playlist_name, &pending.paths);
        } else {
            self.delete_tracks_permanently(&pending.paths);
        }
    }

    pub fn delete_tracks_permanently(&mut self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }

        // Release any open ma_decoder file handles on Windows before removing files from disk.
        let target_set: HashSet<&str> = paths.iter().map(String::as_str).collect();
        let playing_removed = self
            .playing_path
            .as_deref()
            .map(|p| target_set.contains(p))
            .unwrap_or(false);
        for slot in 0..2 {
            let deck_hit = self.player.deck_tracks[slot]
                .as_ref()
                .map(|t| target_set.contains(t.file_path.as_str()))
                .unwrap_or(false);
            let pre_hit = self.player.preloaded_path[slot]
                .as_deref()
                .map(|p| target_set.contains(p))
                .unwrap_or(false);
            if deck_hit || pre_hit || (playing_removed && slot == self.player.active_slot) {
                self.audio.unload_track(slot);
            }
        }

        let mut purged_paths: Vec<String> = Vec::with_capacity(paths.len());
        let mut locked_count = 0usize;
        let mut failed_count = 0usize;

        for path in paths {
            let p = std::path::Path::new(path);
            match std::fs::remove_file(p) {
                Ok(()) => purged_paths.push(path.clone()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    purged_paths.push(path.clone());
                }
                Err(err) => {
                    if err.raw_os_error() == Some(32) {
                        locked_count += 1;
                    } else {
                        failed_count += 1;
                    }
                    diagnostics::line(&format!("remove_file failed for {path}: {err}"));
                }
            }
        }

        if purged_paths.is_empty() {
            if locked_count > 0 {
                self.status =
                    "Файл занят другим приложением или плеером".to_string();
            } else {
                self.status = format!("Не удалось удалить файлы с диска ({failed_count})");
            }
            return;
        }

        let path_set: HashSet<&str> = purged_paths.iter().map(String::as_str).collect();
        if let Err(err) = self.library.purge_tracks(&purged_paths) {
            self.status = format!("Ошибка очистки БД: {err}");
            diagnostics::line(&format!("purge_tracks failed: {err}"));
            return;
        }
        let lib_bg = self.library.clone();
        self.rt.spawn_blocking(move || {
            lib_bg.compact_if_needed(0.1);
        });

        // Remove from queue, history, caches, and selection
        self.player
            .queue
            .retain(|t| !path_set.contains(t.file_path.as_str()));
        self.player
            .history
            .retain(|t| !path_set.contains(t.file_path.as_str()));
        self.failed_preloads
            .retain(|p| !path_set.contains(p.as_str()));
        self.cover_cache
            .retain(|(p, _)| !path_set.contains(p.as_str()));
        self.selected_tracks
            .retain(|p| !path_set.contains(p.as_str()));
        if self
            .selection_anchor
            .as_deref()
            .map(|a| path_set.contains(a))
            .unwrap_or(false)
        {
            self.selection_anchor = None;
        }

        // Clear matching preloaded / deck tracks
        for slot in 0..2 {
            let clear_pre = self.player.preloaded_path[slot]
                .as_deref()
                .map(|p| path_set.contains(p))
                .unwrap_or(false);
            if clear_pre {
                self.player.preloaded_path[slot] = None;
            }
            let clear_deck = self.player.deck_tracks[slot]
                .as_ref()
                .map(|t| path_set.contains(t.file_path.as_str()))
                .unwrap_or(false);
            if clear_deck {
                self.player.deck_tracks[slot] = None;
                self.deck_live[slot] = DeckLiveStateC::default();
                self.deck_waveforms[slot] = DeckWaveformWindow::default();
            }
        }
        if self
            .preload_inflight
            .as_ref()
            .map(|(_, p)| path_set.contains(p.as_str()))
            .unwrap_or(false)
        {
            self.preload_inflight = None;
        }

        // Reset playback mirror if the currently playing track was removed
        if playing_removed {
            self.player.is_playing = false;
            self.player.current_track = None;
            self.playing_path = None;
            self.playback = Playback::default();
        }

        self.tracks
            .retain(|t| !path_set.contains(t.file_path.as_str()));
        self.search_haystack = build_search_haystack(&self.tracks);
        self.playlists = self.library.get_playlists().unwrap_or_default();
        self.artists = artists::build_artist_cards(&self.tracks);
        self.artist_haystack = build_artist_haystack(&self.artists);
        self.style_cards = build_style_cards(&self.tracks);
        if self.duplicates_only {
            self.recompute_duplicates();
        }
        self.refresh_filter();
        self.refresh_artist_detail();

        let count = purged_paths.len();
        if locked_count > 0 || failed_count > 0 {
            let skipped = locked_count + failed_count;
            self.status = format!(
                "Удалено с диска и из кеша: {count} (пропущено: {skipped}, файл занят или нет доступа)"
            );
        } else {
            self.status = format!("Удалено с диска и из кеша: {count}");
        }
        diagnostics::line(&format!(
            "permanently deleted {count} tracks (locked={locked_count}, failed={failed_count})"
        ));
    }

    pub fn clear_selection(&mut self) {
        self.selected_tracks.clear();
        self.selection_anchor = None;
    }

    pub fn handle_track_click(
        &mut self,
        path: &str,
        scope: TrackClickScope,
        shift: bool,
        secondary: bool,
    ) {
        if shift {
            let ordered: Vec<String> = match scope {
                TrackClickScope::Filtered => self
                    .filtered
                    .iter()
                    .map(|&i| self.tracks[i].file_path.clone())
                    .collect(),
                TrackClickScope::Artist(_) => self
                    .artist_detail_indices
                    .iter()
                    .filter_map(|&i| self.tracks.get(i).map(|t| t.file_path.clone()))
                    .collect(),
            };

            let target_pos = ordered.iter().position(|p| p == path);
            let anchor_path = self
                .selection_anchor
                .as_deref()
                .or(self.playing_path.as_deref());
            let anchor_pos = anchor_path.and_then(|a| ordered.iter().position(|p| p == a));

            match (anchor_pos, target_pos) {
                (Some(a), Some(b)) => {
                    let (start, end) = if a <= b { (a, b) } else { (b, a) };
                    if !secondary {
                        self.selected_tracks.clear();
                    }
                    for item in &ordered[start..=end] {
                        self.selected_tracks.insert(item.clone());
                    }
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = Some(ordered[a].clone());
                    }
                }
                (_, Some(_)) => {
                    self.selected_tracks.clear();
                    self.selected_tracks.insert(path.to_string());
                    self.selection_anchor = Some(path.to_string());
                }
                _ => {}
            }
            return;
        }

        if secondary {
            if self.selected_tracks.contains(path) {
                self.selected_tracks.remove(path);
            } else {
                self.selected_tracks.insert(path.to_string());
            }
            self.selection_anchor = Some(path.to_string());
            return;
        }

        self.selected_tracks.clear();
        self.selection_anchor = Some(path.to_string());
        self.play_path(path);
    }

    pub fn set_search(&mut self, query: String) {
        self.search = query;
        self.refresh_filter();
    }

    pub fn toggle_sort(&mut self, column: SortColumn) {
        if self.sort_column == Some(column) {
            self.sort_dir = match self.sort_dir {
                SortDir::Asc => SortDir::Desc,
                SortDir::Desc => SortDir::Asc,
            };
        } else {
            self.sort_column = Some(column);
            self.sort_dir = SortDir::Asc;
        }
        self.refresh_filter();
    }

    pub fn toggle_duplicates(&mut self) {
        self.duplicates_only = !self.duplicates_only;
        if self.duplicates_only {
            self.recompute_duplicates();
            self.status = if self.duplicate_paths.is_empty() {
                "Дубликаты не найдены".to_string()
            } else {
                format!("Найдено потенциальных дубликатов: {}", self.duplicate_paths.len())
            };
        } else {
            self.duplicate_paths.clear();
            self.status.clear();
        }
        self.clear_selection();
        self.refresh_filter();
    }

    fn recompute_duplicates(&mut self) {
        let mut groups: HashMap<(String, String), Vec<(usize, f64)>> = HashMap::new();
        for (idx, t) in self.tracks.iter().enumerate() {
            let key = (t.artist.trim().to_lowercase(), t.title.trim().to_lowercase());
            if key.1.is_empty() {
                continue;
            }
            groups.entry(key).or_default().push((idx, t.duration_sec));
        }

        let mut dupes = HashSet::new();
        for entries in groups.into_values() {
            if entries.len() < 2 {
                continue;
            }
            for i in 0..entries.len() {
                for j in (i + 1)..entries.len() {
                    if (entries[i].1 - entries[j].1).abs() <= 2.0 {
                        dupes.insert(self.tracks[entries[i].0].file_path.clone());
                        dupes.insert(self.tracks[entries[j].0].file_path.clone());
                    }
                }
            }
        }
        self.duplicate_paths = dupes;
    }

    pub fn refresh_filter(&mut self) {
        let needle = self.search.trim().to_lowercase();
        let tokens: Vec<&str> = needle.split_whitespace().collect();
        let playlist_paths: Option<std::collections::HashSet<&str>> = self
            .selected_playlist
            .as_ref()
            .and_then(|name| self.playlists.iter().find(|p| &p.name == name))
            .map(|p| p.track_paths.iter().map(String::as_str).collect());

        self.filtered = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(index, track)| {
                if self.duplicates_only && !self.duplicate_paths.contains(&track.file_path) {
                    return false;
                }
                if let Some(paths) = &playlist_paths {
                    if !paths.contains(track.file_path.as_str()) {
                        return false;
                    }
                }
                if tokens.is_empty() {
                    return true;
                }
                self.search_haystack
                    .get(*index)
                    .map(|h| tokens.iter().all(|tok| h.contains(tok)))
                    .unwrap_or(false)
            })
            .map(|(index, _)| index)
            .collect();

        if let Some(col) = self.sort_column {
            let desc = self.sort_dir == SortDir::Desc;
            let tracks = &self.tracks;
            match col {
                SortColumn::Title => {
                    self.filtered.sort_by_cached_key(|&i| tracks[i].title.to_lowercase());
                }
                SortColumn::Artist => {
                    self.filtered.sort_by_cached_key(|&i| tracks[i].artist.to_lowercase());
                }
                SortColumn::Bpm => {
                    self.filtered.sort_by(|&a, &b| {
                        tracks[a]
                            .bpm
                            .partial_cmp(&tracks[b].bpm)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
                SortColumn::Key => {
                    self.filtered
                        .sort_by_cached_key(|&i| tracks[i].key_signature.to_lowercase());
                }
                SortColumn::Duration => {
                    self.filtered.sort_by(|&a, &b| {
                        tracks[a]
                            .duration_sec
                            .partial_cmp(&tracks[b].duration_sec)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
            }
            if desc {
                self.filtered.reverse();
            }
        } else if self.duplicates_only {
            let tracks = &self.tracks;
            self.filtered
                .sort_by_cached_key(|&i| (tracks[i].artist.to_lowercase(), tracks[i].title.to_lowercase()));
        }

        if self.track_item_sizes.len() != self.filtered.len() {
            self.track_item_sizes = Rc::new(vec![size(px(0.), px(38.)); self.filtered.len()]);
        }

        self.filtered_artists = self
            .artist_haystack
            .iter()
            .enumerate()
            .filter(|(_, h)| tokens.is_empty() || tokens.iter().all(|tok| h.contains(tok)))
            .map(|(index, _)| index)
            .collect();
        if self.artist_item_sizes.len() != self.filtered_artists.len() {
            self.artist_item_sizes =
                Rc::new(vec![size(px(0.), px(42.)); self.filtered_artists.len()]);
        }

        if self.shuffle {
            let current = self.playing_path.as_ref().and_then(|path| {
                self.filtered
                    .iter()
                    .position(|&i| &self.tracks[i].file_path == path)
            });
            self.shuffle_deck.rebuild(self.filtered.len(), current);
        }
        self.summary = self.compute_summary();
    }

    fn refresh_artist_detail(&mut self) {
        let Some(artist_name) = self.selected_artist.as_deref() else {
            self.artist_detail_indices.clear();
            return;
        };
        self.artist_detail_indices = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                artists::split_artists(&t.artist)
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(artist_name))
            })
            .map(|(i, _)| i)
            .collect();
    }

    /// Rendered in the library toolbar; cached so a 30 FPS ticker does not
    /// rebuild a `HashSet` of artists on every frame.
    pub fn summary(&self) -> &str {
        &self.summary
    }

    fn compute_summary(&self) -> String {
        let artists = self
            .filtered
            .iter()
            .map(|&i| self.tracks[i].artist.as_str())
            .collect::<std::collections::HashSet<_>>()
            .len();
        format!(
            "{} треков · {} · {} артистов",
            self.filtered.len(),
            format::format_total_duration(self.total_duration()),
            artists
        )
    }

    pub fn select_playlist(&mut self, name: Option<String>) {
        self.selected_playlist = name;
        self.duplicates_only = false;
        self.duplicate_paths.clear();
        self.clear_selection();
        self.refresh_filter();
    }

    pub fn total_duration(&self) -> f64 {
        self.filtered
            .iter()
            .map(|&i| self.tracks[i].duration_sec)
            .sum()
    }

    pub fn scan_default(&mut self) {
        self.scan_directory(PathBuf::from(self.music_dir.clone()));
    }

    pub fn scan_directory(&mut self, dir: PathBuf) {
        if !dir.is_dir() {
            self.status = format!("Folder not found: {}", dir.display());
            diagnostics::line(&format!("scan skipped, not a directory: {}", dir.display()));
            return;
        }
        self.status = format!("Scanning {} …", dir.display());
        diagnostics::line(&format!("scan started: {}", dir.display()));

        let library = self.library.clone();
        let pending = self.pending.clone();
        self.rt.spawn(async move {
            match library.scan_directory_fast(&dir).await {
                Ok(updated) => {
                    diagnostics::line(&format!("scan ok: {updated} updated"));
                    pending.lock().unwrap().push(UiMsg::LibraryChanged);
                }
                Err(error) => {
                    pending
                        .lock()
                        .unwrap()
                        .push(UiMsg::ScanFailed(error.to_string()));
                }
            }
        });
    }

    /// Native folder picker. It must never run on the UI thread: on Windows the
    /// modal dialog pumps its own message loop and re-enters winit, which kills
    /// the process. Run it on a blocking pool thread and hand the result back
    /// through the ticker.
    pub fn choose_folder(&self) {
        let pending = self.pending.clone();
        self.rt.spawn_blocking(move || {
            let picked = rfd::FileDialog::new().pick_folder();
            diagnostics::line(&format!("folder picker returned: {picked:?}"));
            pending.lock().unwrap().push(UiMsg::FolderPicked(picked));
        });
    }

    // -------------------------------------------------------------- playback

    pub fn play_index(&mut self, filtered_index: usize) {
        let Some(&track_index) = self.filtered.get(filtered_index) else {
            return;
        };
        let track = self.tracks[track_index].clone();
        if self.playing_path.as_deref() == Some(track.file_path.as_str()) {
            self.toggle_play();
            return;
        }
        if self.shuffle {
            self.shuffle_deck
                .rebuild(self.filtered.len(), Some(filtered_index));
        }
        self.start_track(track);
    }

    pub fn play_path(&mut self, file_path: &str) {
        if self.playing_path.as_deref() == Some(file_path) {
            self.toggle_play();
            return;
        }
        if let Some(track) = self
            .tracks
            .iter()
            .find(|track| track.file_path == file_path)
            .cloned()
        {
            if self.shuffle {
                let current_in_filtered = self
                    .filtered
                    .iter()
                    .position(|&i| self.tracks[i].file_path == file_path);
                self.shuffle_deck
                    .rebuild(self.filtered.len(), current_in_filtered);
            }
            self.start_track(track);
        } else {
            diagnostics::line(&format!("play_path: track not found: {file_path}"));
        }
    }

    fn start_track(&mut self, track: TrackRecord) {
        self.active_mix_style = None;
        let item = TrackItem {
            file_path: track.file_path.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            genre: track.genre.clone(),
            mood: track.mood.clone(),
            bpm: track.bpm,
            key_signature: track.key_signature.clone(),
            duration_sec: track.duration_sec,
            waveform: Vec::new(),
            beat_offset_sec: track.beat_offset_sec,
            mix_in_sec: track.mix_in_sec,
            mix_out_sec: track.mix_out_sec,
            loudness_db: track.loudness_db,
        };
        if !self.player.play_track(item) {
            self.status = format!("Playback failed (unreadable or missing file): {}", track.title);
            diagnostics::line(&format!("failed to play track: {}", track.file_path));
            return;
        }

        self.status = format!("Playing: {} - {}", track.artist, track.title);
        diagnostics::line(&format!("now playing: {} - {}", track.artist, track.title));

        self.playback = Playback {
            title: track.title.clone(),
            artist: track.artist.clone(),
            album_meta: track.mood.clone(),
            bpm: track.bpm,
            key: track.key_signature.clone(),
            duration: track.duration_sec,
            position: 0.0,
            playing: true,
            cover: None,
        };
        self.playing_path = Some(track.file_path.clone());
        self.gradient_index = super::theme::random_gradient_index(Some(self.gradient_index));
        self.load_cover(track.file_path);
    }

    fn lookup_cover_cache(&mut self, path: &str) -> Option<Option<Arc<Image>>> {
        let pos = self.cover_cache.iter().position(|(p, _)| p == path)?;
        let entry = self.cover_cache.remove(pos)?;
        let image = entry.1.clone();
        self.cover_cache.push_back(entry);
        Some(image)
    }

    fn cache_cover(&mut self, path: &str, image: Option<Arc<Image>>) {
        if let Some(pos) = self.cover_cache.iter().position(|(p, _)| p == path) {
            self.cover_cache.remove(pos);
        }
        if self.cover_cache.len() >= COVER_CACHE_CAPACITY {
            self.cover_cache.pop_front();
        }
        self.cover_cache.push_back((path.to_string(), image));
    }

    fn load_cover(&mut self, path: String) {
        if let Some(cached) = self.lookup_cover_cache(&path) {
            self.playback.cover = cached;
            return;
        }
        let pending = self.pending.clone();
        self.rt.spawn(async move {
            let worker_path = path.clone();
            let meta = tokio::task::spawn_blocking(move || {
                extract_metadata(std::path::Path::new(&worker_path))
            })
            .await
            .ok();
            let image = meta
                .and_then(|meta: AudioMetadata| meta.cover)
                .filter(|cover| !cover.png_bytes.is_empty())
                .map(|cover| Arc::new(Image::from_bytes(ImageFormat::Png, cover.png_bytes)));
            pending.lock().unwrap().push(UiMsg::Cover { path, image });
        });
    }

    pub fn toggle_play(&mut self) {
        if self.playing_path.is_none() {
            let start_slot = if self.shuffle && !self.filtered.is_empty() {
                if self.shuffle_deck.len() != self.filtered.len() {
                    self.shuffle_deck.rebuild(self.filtered.len(), None);
                }
                self.shuffle_deck.first().unwrap_or(0)
            } else {
                0
            };
            if start_slot < self.filtered.len() {
                self.play_index(start_slot);
            } else {
                self.status = "No tracks to play".to_string();
                diagnostics::line("toggle_play: no tracks available");
            }
            return;
        }
        self.player.toggle_play();
        self.playback.playing = self.player.is_playing;
        diagnostics::line(&format!("toggle_play: playing={}", self.playback.playing));
    }

    pub fn play_next(&mut self) {
        // Endless style-mix refill: when the planned queue runs out, generate a fresh wave.
        if self.player.queue.is_empty() {
            if let Some(style_id) = self.active_mix_style {
                self.refill_style_mix_queue(style_id);
            }
        }

        let max_attempts = (self.player.queue.len() + self.filtered.len()).max(1);
        let mut attempts = 0;

        while attempts < max_attempts {
            attempts += 1;
            let next = if let Some(queued) = self.player.pop_next_track() {
                Some(queued)
            } else if self.filtered.is_empty() {
                None
            } else if self.shuffle {
                let slot = self.shuffle_deck.next(self.filtered.len());
                slot.and_then(|i| self.filtered.get(i).copied())
                    .map(|track_idx| self.track_item(track_idx))
            } else {
                let current = self.playing_path.as_ref().and_then(|path| {
                    self.filtered
                        .iter()
                        .position(|&i| &self.tracks[i].file_path == path)
                });
                let slot = current
                    .map(|position| (position + 1) % self.filtered.len())
                    .unwrap_or(0);
                Some(self.track_item(self.filtered[slot]))
            };

            let Some(item) = next else {
                self.player.is_playing = false;
                self.playback.playing = false;
                return;
            };

            let item_path = item.file_path.clone();
            let item_title = item.title.clone();
            if self.player.play_track(item) {
                self.sync_from_player();
                return;
            } else {
                diagnostics::line(&format!(
                    "play_next: unreadable or missing file {item_path}, skipping"
                ));
                self.status = format!("Skipped unreadable track: {item_title}");
            }
        }

        self.player.is_playing = false;
        self.playback.playing = false;
        self.status = "No playable tracks found".to_string();
    }

    pub fn play_prev(&mut self) {
        if self.shuffle {
            self.shuffle_deck.prev();
        }
        if let Some(previous) = self.player.history.pop() {
            if self.player.play_track(previous) {
                self.sync_from_player();
                return;
            }
        }
        self.player.seek(0.0);
        self.playback.position = 0.0;
    }

    fn track_item(&self, index: usize) -> TrackItem {
        Self::record_to_item(&self.tracks[index])
    }

    fn record_to_item(track: &TrackRecord) -> TrackItem {
        TrackItem {
            file_path: track.file_path.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            genre: track.genre.clone(),
            mood: track.mood.clone(),
            bpm: track.bpm,
            key_signature: track.key_signature.clone(),
            duration_sec: track.duration_sec,
            waveform: Vec::new(),
            beat_offset_sec: track.beat_offset_sec,
            mix_in_sec: track.mix_in_sec,
            mix_out_sec: track.mix_out_sec,
            loudness_db: track.loudness_db,
        }
    }

    fn refill_style_mix_queue(&mut self, style_id: StyleId) {
        self.schedule_mix_plan(style_id, false);
    }

    fn schedule_mix_plan(&mut self, style_id: StyleId, start_now: bool) {
        if self.mix_plan_inflight == Some(style_id) && !start_now {
            return;
        }
        self.mix_plan_inflight = Some(style_id);
        let tracks = self.tracks.clone();
        let pending = self.pending.clone();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5A17_1234);
        self.rt.spawn_blocking(move || {
            let assignments = classify_library(&tracks);
            let pool: Vec<TrackRecord> = tracks
                .into_iter()
                .filter(|t| assignments.get(&t.file_path) == Some(&style_id))
                .collect();
            let planned = if pool.is_empty() {
                Vec::new()
            } else {
                let profile = profile_for(style_id);
                plan_mix_queue(&pool, profile, seed)
                    .iter()
                    .map(Self::record_to_item)
                    .collect()
            };
            pending.lock().unwrap().push(UiMsg::MixPlanned {
                style_id,
                tracks: planned,
                start_now,
            });
        });
    }

    fn preload_next_in_background(&mut self) {
        if self.player.queue.is_empty() {
            if let Some(style_id) = self.active_mix_style {
                self.refill_style_mix_queue(style_id);
            }
        }
        let Some(next) = self.player.queue.front().cloned() else {
            return;
        };
        if self.failed_preloads.contains(&next.file_path) {
            return;
        }
        let target_slot = 1 - self.player.active_slot;
        if self.player.preloaded_path[target_slot].as_deref() == Some(next.file_path.as_str()) {
            return;
        }
        if self
            .preload_inflight
            .as_ref()
            .map(|(s, p)| *s == target_slot && p == &next.file_path)
            .unwrap_or(false)
        {
            return;
        }
        self.preload_inflight = Some((target_slot, next.file_path.clone()));
        let audio = self.audio.clone();
        let pending = self.pending.clone();
        self.rt.spawn_blocking(move || {
            let ok = audio.preload_track(
                target_slot,
                &next.file_path,
                next.bpm,
                next.beat_offset_sec,
                next.loudness_db,
            );
            pending.lock().unwrap().push(UiMsg::TrackPreloaded {
                slot: target_slot,
                track: next,
                ok,
            });
        });
    }

    pub fn toggle_mix_waves(&mut self) {
        self.show_mix_waves = !self.show_mix_waves;
        self.library
            .set_setting(
                "show_mix_waves",
                if self.show_mix_waves { "true" } else { "false" },
            )
            .ok();
    }

    pub fn set_mix_bars(&mut self, bars: i32) {
        self.mix_bars = bars.clamp(4, 16);
        self.audio.set_automix_bars(self.mix_bars);
        self.status = format!("Длина сведения: {} тактов", self.mix_bars);
    }

    pub fn trigger_mix_now(&mut self) {
        if !self.automix {
            self.automix = true;
            self.player.set_automix(true);
        }
        self.play_next();
    }

    /// Launch an automated DJ-mixed set for the chosen style card.
    pub fn start_style_mix(&mut self, style_id: StyleId) {
        let profile = profile_for(style_id);
        self.active_mix_style = Some(style_id);
        self.player.queue.clear();

        // Configure engine automix profile tailored to this style
        self.automix = true;
        self.crossfade = profile.crossfade_sec;
        self.player.set_automix(true);
        self.player.set_crossfade(profile.crossfade_sec);
        self.audio.set_automix_profile(
            profile.transition_mode as i32,
            profile.crossfade_sec,
            profile.beat_sync,
            profile.bass_swap,
        );
        let _ = self.library.set_setting("automix", "true");
        let _ = self
            .library
            .set_setting("crossfade", &profile.crossfade_sec.to_string());

        self.status = format!("Планирую DJ-микс «{}»…", profile.title);
        self.schedule_mix_plan(style_id, true);
        diagnostics::line(&format!(
            "start_style_mix: queued async plan style={} mode={:?} cf={}s",
            style_id.as_str(),
            profile.transition_mode,
            profile.crossfade_sec
        ));
    }

    fn sync_from_player(&mut self) {
        if let Some(track) = self.player.current_track.clone() {
            self.playback = Playback {
                title: track.title.clone(),
                artist: track.artist.clone(),
                album_meta: track.mood.clone(),
                bpm: track.bpm,
                key: track.key_signature.clone(),
                duration: track.duration_sec,
                position: 0.0,
                playing: self.player.is_playing,
                cover: None,
            };
            self.playing_path = Some(track.file_path.clone());
            self.gradient_index = super::theme::random_gradient_index(Some(self.gradient_index));
            self.load_cover(track.file_path);
        }
    }

    pub fn seek(&mut self, seconds: f64) {
        let seconds = seconds.clamp(0.0, self.playback.duration.max(0.0));
        self.player.seek(seconds);
        self.playback.position = seconds;
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        self.player.set_volume(self.volume);
    }

    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        if self.shuffle {
            let current = self.playing_path.as_ref().and_then(|path| {
                self.filtered
                    .iter()
                    .position(|&i| &self.tracks[i].file_path == path)
            });
            self.shuffle_deck.rebuild(self.filtered.len(), current);
        }
    }

    pub fn toggle_repeat(&mut self) {
        self.repeat = !self.repeat;
    }

    pub fn toggle_automix(&mut self) {
        self.automix = !self.automix;
        self.player.set_automix(self.automix);
        self.library
            .set_setting("automix", if self.automix { "true" } else { "false" })
            .ok();
    }

    pub fn toggle_visualizer(&mut self) {
        self.visualizer = !self.visualizer;
        self.library
            .set_setting("visualizer", if self.visualizer { "true" } else { "false" })
            .ok();
    }

    pub fn toggle_equalizer(&mut self) {
        self.show_equalizer = !self.show_equalizer;
    }

    pub fn toggle_queue(&mut self) {
        self.show_queue = !self.show_queue;
    }

    pub fn set_view(&mut self, view: View) {
        if self.view != view {
            self.clear_selection();
        }
        self.view = view;
    }

    pub fn open_tracks(&mut self) {
        self.selected_playlist = None;
        self.selected_artist = None;
        self.duplicates_only = false;
        self.duplicate_paths.clear();
        self.clear_selection();
        self.shuffle = false;
        self.view = View::Library;
        self.refresh_filter();
    }

    pub fn open_wave(&mut self) {
        self.selected_playlist = None;
        self.selected_artist = None;
        self.duplicates_only = false;
        self.duplicate_paths.clear();
        self.clear_selection();
        self.shuffle = true;
        self.view = View::Wave;
        self.refresh_filter();
        if self.playing_path.is_none() && !self.filtered.is_empty() {
            if let Some(slot) = self.shuffle_deck.first() {
                self.play_index(slot);
            }
        }
    }

    pub fn open_artist(&mut self, name: String) {
        self.selected_artist = Some(name);
        self.clear_selection();
        self.refresh_artist_detail();
        self.view = View::ArtistDetail;
    }

    pub fn play_artist(&mut self, artist: &str, shuffle: bool) {
        let matching: Vec<usize> = if self.selected_artist.as_deref() == Some(artist)
            && !self.artist_detail_indices.is_empty()
        {
            self.artist_detail_indices.clone()
        } else {
            self.tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    artists::split_artists(&t.artist)
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(artist))
                })
                .map(|(i, _)| i)
                .collect()
        };
        if matching.is_empty() {
            return;
        }
        self.shuffle = shuffle;
        self.player.queue.clear();
        if shuffle {
            let mut order = matching;
            let mut seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9_7F4A_7C15);
            for i in (1..order.len()).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let j = (seed as usize) % (i + 1);
                order.swap(i, j);
            }
            let first = self.tracks[order[0]].clone();
            for &idx in &order[1..] {
                self.player.queue_track(self.track_item(idx));
            }
            self.start_track(first);
        } else {
            let first = self.tracks[matching[0]].clone();
            for &idx in &matching[1..] {
                self.player.queue_track(self.track_item(idx));
            }
            self.start_track(first);
        }
    }

    pub fn randomize_gradient(&mut self) {
        self.gradient_index = super::theme::random_gradient_index(Some(self.gradient_index));
    }

    // ----------------------------------------------------------------- queue

    pub fn queue_add(&mut self, filtered_index: usize) {
        let Some(&index) = self.filtered.get(filtered_index) else {
            return;
        };
        let item = self.track_item(index);
        self.player.queue_track(item);
    }

    pub fn queue_add_by_path(&mut self, path: &str) {
        if let Some(index) = self.tracks.iter().position(|track| track.file_path == path) {
            let item = self.track_item(index);
            self.player.queue_track(item);
        }
    }

    pub fn queue_remove(&mut self, position: usize) {
        if position < self.player.queue.len() {
            self.player.queue.remove(position);
        }
    }

    pub fn queue_clear(&mut self) {
        self.player.queue.clear();
    }

    // ------------------------------------------------------------------- DSP

    pub fn set_eq_band(&mut self, band: usize, value: f32) {
        if band < self.eq.len() {
            self.eq[band] = value;
            self.apply_eq();
        }
    }

    pub fn reset_eq(&mut self) {
        self.eq = [0.0; 10];
        self.apply_eq();
    }

    fn apply_eq(&mut self) {
        let slot = self.player.active_slot;
        self.player.set_eq10(self.eq);
        self.audio.set_eq10(slot, &self.eq);
    }

    pub fn set_dsp_param(&mut self, key: &'static str, value: f32) {
        match key {
            "limiter" => self.dsp.limiter_boost = value,
            "width" => self.dsp.stereo_width = value,
            "reverb" => self.dsp.reverb_mix = value,
            "bass" => self.dsp.bass_boost = value,
            "treble" => self.dsp.treble_exciter = value,
            _ => return,
        }
        self.apply_dsp();
    }

    fn apply_dsp(&mut self) {
        let dsp = self.dsp;
        let slot = self.player.active_slot;
        self.player.set_dsp(dsp);
        self.audio.set_dsp(slot, &dsp);
    }

    // -------------------------------------------------------------- settings

    pub fn set_crossfade(&mut self, duration: f64) {
        self.crossfade = duration;
        self.player.set_crossfade(duration);
        self.library
            .set_setting("crossfade", &duration.to_string())
            .ok();
    }

    pub fn persist_volume(&self) {
        self.library
            .set_setting("volume", &self.volume.to_string())
            .ok();
    }

    pub fn set_device(&mut self, device_id: String) {
        if self.audio.set_audio_device(&device_id) {
            self.device_id = device_id.clone();
            self.library.set_setting("device", &device_id).ok();
        }
    }

    pub fn set_music_dir(&mut self, dir: PathBuf) {
        self.music_dir = dir.to_string_lossy().to_string();
        self.library.set_setting("music_dir", &self.music_dir).ok();
        self.scan_directory(dir);
    }
}

fn build_search_haystack(tracks: &[TrackRecord]) -> Vec<String> {
    tracks
        .iter()
        .map(|t| {
            let bpm = if t.bpm > 0.0 {
                (t.bpm.round() as i64).to_string()
            } else {
                String::new()
            };
            format!(
                "{}\0{}\0{}\0{}",
                t.title.to_lowercase(),
                t.artist.to_lowercase(),
                t.key_signature.to_lowercase(),
                bpm
            )
        })
        .collect()
}

fn build_artist_haystack(artists: &[ArtistCard]) -> Vec<String> {
    artists
        .iter()
        .map(|a| format!("{}\0{}", a.name.to_lowercase(), a.genre.to_lowercase()))
        .collect()
}

pub fn default_music_dir() -> String {
    dirs::home_dir()
        .map(|home| home.join(".synapse").join("music"))
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_else(|| "music".to_string())
}
