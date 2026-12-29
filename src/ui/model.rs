//! Small value types shared between the state entity and the views.

use crate::mix::StyleId;
use crate::state::TrackItem;
use gpui_kit::*;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Library,
    Wave,
    Mixes,
    Artists,
    ArtistDetail,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Title,
    Artist,
    Bpm,
    Key,
    Duration,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

/// Work handed back from a Tokio / blocking task to the UI thread.
pub enum UiMsg {
    LibraryChanged,
    ScanFailed(String),
    Cover {
        path: String,
        image: Option<Arc<Image>>,
    },
    FolderPicked(Option<PathBuf>),
    TrackPreloaded {
        slot: usize,
        track: TrackItem,
        ok: bool,
    },
    MixPlanned {
        style_id: StyleId,
        tracks: Vec<TrackItem>,
        start_now: bool,
    },
}

/// Mirror of what the player card shows. Owned by `AppState`, read by the views.
#[derive(Default)]
pub struct Playback {
    pub title: String,
    pub artist: String,
    pub album_meta: String,
    pub bpm: f64,
    pub key: String,
    pub duration: f64,
    pub position: f64,
    pub playing: bool,
    pub cover: Option<Arc<Image>>,
}
