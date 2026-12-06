//! Hybrid ID3 tag + acoustic-centroid style classifier for heterogeneous local libraries.

use std::collections::HashMap;

use crate::library::db::TrackRecord;
use super::profiles::{profile_for, StyleId, StyleProfile, ALL_STYLE_PROFILES};

#[derive(Debug, Clone)]
pub struct StyleCard {
    pub profile: StyleProfile,
    pub track_count: usize,
    pub avg_bpm: f64,
    pub total_duration_sec: f64,
    pub sample_tracks: Vec<String>,
}

/// Normalize raw genre string and map it to one of the curated `StyleId`s.
/// Returns `None` when the tag is missing, generic ("Unknown Genre", "Music"), or mojibake.
pub fn classify_track_by_tag(genre: &str, artist: &str, title: &str) -> Option<StyleId> {
    let g = genre.trim().to_lowercase();
    let combined_hint = format!("{} {}", artist.to_lowercase(), title.to_lowercase());

    if !g.is_empty() && g != "unknown genre" && g != "music" && g != "other" && !g.contains('\u{fffd}') {
        // Techno / Industrial / Acid
        if g.contains("techno")
            || g.contains("minimal")
            || g.contains("acid")
            || g.contains("rave")
            || g.contains("hardstyle")
            || g.contains("trance")
            || g.contains("psy")
        {
            return Some(StyleId::Techno);
        }

        // Drum & Bass / Jungle
        if g.contains("dnb")
            || g.contains("drum & bass")
            || g.contains("drum and bass")
            || g.contains("jungle")
            || g.contains("neurofunk")
            || g.contains("breakbeat")
        {
            return Some(StyleId::DnB);
        }

        // Phonk / Memphis
        if g.contains("phonk") || g.contains("memphis") {
            return Some(StyleId::Phonk);
        }

        // Rap / Hip-Hop / Trap
        if g.contains("rap")
            || g.contains("hip-hop")
            || g.contains("hip hop")
            || g.contains("hiphop")
            || g.contains("trap")
            || g.contains("drill")
            || g.contains("grime")
            || g.contains("r&b")
            || g.contains("rnb")
        {
            return Some(StyleId::Rap);
        }

        // Rock / Punk / Metal / Alternative
        if g.contains("rock")
            || g.contains("punk")
            || g.contains("metal")
            || g.contains("alternative")
            || g.contains("grunge")
            || g.contains("post-punk")
            || g.contains("hardcore")
            || g.contains("indie")
        {
            return Some(StyleId::Rock);
        }

        // Chill / Lo-Fi / Ambient / Soundtrack
        if g.contains("chill")
            || g.contains("lofi")
            || g.contains("lo-fi")
            || g.contains("ambient")
            || g.contains("downtempo")
            || g.contains("relax")
            || g.contains("classical")
            || g.contains("jazz")
            || g.contains("acoustic")
            || g.contains("soundtrack")
            || g.contains("ost")
        {
            return Some(StyleId::Chill);
        }

        // Electronic / House / EDM / Synthwave
        if g.contains("electron")
            || g.contains("house")
            || g.contains("edm")
            || g.contains("synthwave")
            || g.contains("cyberpunk")
            || g.contains("dubstep")
            || g.contains("electro")
            || g.contains("club")
        {
            return Some(StyleId::Electronic);
        }

        // Pop / Dance / Disco
        if g.contains("pop")
            || g.contains("dance")
            || g.contains("disco")
            || g.contains("funk")
            || g.contains("soul")
            || g.contains("shanson")
        {
            return Some(StyleId::Pop);
        }
    }

    // Light keyword fallback in title/artist for untagged remixes/OSTs
    if combined_hint.contains("phonk") {
        return Some(StyleId::Phonk);
    }
    if combined_hint.contains("techno") {
        return Some(StyleId::Techno);
    }
    if combined_hint.contains("dnb") || combined_hint.contains("drum & bass") {
        return Some(StyleId::DnB);
    }
    if combined_hint.contains("lofi") || combined_hint.contains("lo-fi") || combined_hint.contains("ambient") {
        return Some(StyleId::Chill);
    }

    None
}

#[derive(Debug, Clone, Copy)]
struct AcousticVec {
    bpm_norm: f64,
    energy: f64,
    bass_ratio: f64,
    brightness: f64,
    percussiveness: f64,
}

impl AcousticVec {
    fn from_track(t: &TrackRecord) -> Self {
        let bpm_norm = ((t.bpm - 60.0) / 130.0).clamp(0.0, 1.0);
        Self {
            bpm_norm,
            energy: t.energy.clamp(0.0, 1.0) as f64,
            bass_ratio: t.bass_ratio.clamp(0.0, 1.0) as f64,
            brightness: t.brightness.clamp(0.0, 1.0) as f64,
            percussiveness: t.percussiveness.clamp(0.0, 1.0) as f64,
        }
    }

    fn distance_sq(&self, other: &Self) -> f64 {
        let db = (self.bpm_norm - other.bpm_norm) * 1.6;
        let de = (self.energy - other.energy) * 1.1;
        let dbs = (self.bass_ratio - other.bass_ratio) * 1.2;
        let dbr = (self.brightness - other.brightness) * 0.9;
        let dp = (self.percussiveness - other.percussiveness) * 1.3;
        db * db + de * de + dbs * dbs + dbr * dbr + dp * dp
    }
}

/// Rule-based acoustic fallback when no centroid is available.
fn classify_by_acoustics_fallback(t: &TrackRecord) -> StyleId {
    if t.bpm >= 158.0 && t.percussiveness >= 0.4 {
        return StyleId::DnB;
    }
    if t.energy < 0.35 && t.percussiveness < 0.45 {
        return StyleId::Chill;
    }
    if t.bpm >= 122.0 && t.bpm <= 152.0 && t.bass_ratio >= 0.45 && t.percussiveness >= 0.55 {
        return StyleId::Techno;
    }
    if t.bpm >= 75.0 && t.bpm <= 108.0 && t.bass_ratio >= 0.35 {
        return StyleId::Rap;
    }
    if t.bpm >= 115.0 && t.bpm <= 135.0 {
        return StyleId::Electronic;
    }
    if t.brightness >= 0.6 && t.energy >= 0.55 {
        return StyleId::Rock;
    }
    StyleId::Electronic
}

/// Classify every track in the library:
/// 1. Tagged tracks are assigned directly and build per-style acoustic centroids from the user's own library.
/// 2. Untagged tracks (`Unknown Genre`, etc.) are matched to the closest populated style centroid
///    (requiring >= 3 reference tracks in that style), falling back to acoustic heuristics.
pub fn classify_library(tracks: &[TrackRecord]) -> HashMap<String, StyleId> {
    let mut assignments: HashMap<String, StyleId> = HashMap::with_capacity(tracks.len());
    let mut sum_vecs: HashMap<StyleId, (f64, f64, f64, f64, f64, usize)> = HashMap::new();
    let mut untagged: Vec<&TrackRecord> = Vec::new();

    for track in tracks {
        // Respect persisted manual/computed style if valid, otherwise inspect tags
        if let Some(style) = classify_track_by_tag(&track.genre, &track.artist, &track.title) {
            assignments.insert(track.file_path.clone(), style);
            let v = AcousticVec::from_track(track);
            let entry = sum_vecs.entry(style).or_insert((0.0, 0.0, 0.0, 0.0, 0.0, 0));
            entry.0 += v.bpm_norm;
            entry.1 += v.energy;
            entry.2 += v.bass_ratio;
            entry.3 += v.brightness;
            entry.4 += v.percussiveness;
            entry.5 += 1;
        } else {
            untagged.push(track);
        }
    }

    let centroids: Vec<(StyleId, AcousticVec)> = sum_vecs
        .into_iter()
        .filter(|(_, (_, _, _, _, _, count))| *count >= 3)
        .map(|(style, (b, e, ba, br, p, count))| {
            let n = count as f64;
            (
                style,
                AcousticVec {
                    bpm_norm: b / n,
                    energy: e / n,
                    bass_ratio: ba / n,
                    brightness: br / n,
                    percussiveness: p / n,
                },
            )
        })
        .collect();

    for track in untagged {
        let style = if !centroids.is_empty() {
            let v = AcousticVec::from_track(track);
            centroids
                .iter()
                .min_by(|(_, a), (_, b)| {
                    v.distance_sq(a)
                        .partial_cmp(&v.distance_sq(b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(s, _)| *s)
                .unwrap_or_else(|| classify_by_acoustics_fallback(track))
        } else {
            classify_by_acoustics_fallback(track)
        };
        assignments.insert(track.file_path.clone(), style);
    }

    assignments
}

/// Build UI-ready style cards for every style that has at least 1 track in the library,
/// sorted by track count descending.
pub fn build_style_cards(tracks: &[TrackRecord]) -> Vec<StyleCard> {
    let assignments = classify_library(tracks);
    let mut grouped: HashMap<StyleId, Vec<&TrackRecord>> = HashMap::new();

    for track in tracks {
        if let Some(&style) = assignments.get(&track.file_path) {
            grouped.entry(style).or_default().push(track);
        }
    }

    let mut cards: Vec<StyleCard> = ALL_STYLE_PROFILES
        .iter()
        .filter_map(|profile| {
            let list = grouped.get(&profile.id)?;
            if list.is_empty() {
                return None;
            }
            let track_count = list.len();
            let avg_bpm = list.iter().map(|t| t.bpm).sum::<f64>() / track_count as f64;
            let total_duration_sec = list.iter().map(|t| t.duration_sec).sum::<f64>();
            let sample_tracks = list
                .iter()
                .take(4)
                .map(|t| t.file_path.clone())
                .collect();

            Some(StyleCard {
                profile: *profile_for(profile.id),
                track_count,
                avg_bpm: avg_bpm.round(),
                total_duration_sec,
                sample_tracks,
            })
        })
        .collect();

    cards.sort_by(|a, b| b.track_count.cmp(&a.track_count));
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_track(path: &str, genre: &str, bpm: f64, energy: f32, bass: f32, perc: f32) -> TrackRecord {
        TrackRecord {
            file_path: path.to_string(),
            title: "Test".to_string(),
            artist: "Artist".to_string(),
            genre: genre.to_string(),
            mood: "energetic".to_string(),
            bpm,
            key_signature: "8A".to_string(),
            duration_sec: 200.0,
            waveform: vec![],
            size: 1000,
            mod_time: 1000,
            beat_offset_sec: 0.0,
            mix_in_sec: 0.0,
            mix_out_sec: 190.0,
            loudness_db: -12.0,
            energy,
            bass_ratio: bass,
            brightness: 0.5,
            percussiveness: perc,
        }
    }

    #[test]
    fn test_tag_classification_russian_and_english() {
        assert_eq!(classify_track_by_tag("rusrap", "", ""), Some(StyleId::Rap));
        assert_eq!(classify_track_by_tag("HARD TECHNO", "", ""), Some(StyleId::Techno));
        assert_eq!(classify_track_by_tag("phonkgenre", "", ""), Some(StyleId::Phonk));
        assert_eq!(classify_track_by_tag("dnb", "", ""), Some(StyleId::DnB));
        assert_eq!(classify_track_by_tag("numetal", "", ""), Some(StyleId::Rock));
        assert_eq!(classify_track_by_tag("electronics", "", ""), Some(StyleId::Electronic));
        assert_eq!(classify_track_by_tag("Unknown Genre", "", ""), None);
    }

    #[test]
    fn test_untagged_matches_nearest_library_centroid() {
        let tracks = vec![
            dummy_track("t1.mp3", "Techno", 134.0, 0.85, 0.75, 0.85),
            dummy_track("t2.mp3", "Techno", 136.0, 0.82, 0.72, 0.80),
            dummy_track("t3.mp3", "Techno", 132.0, 0.88, 0.78, 0.88),
            dummy_track("r1.mp3", "rusrap", 90.0, 0.55, 0.50, 0.40),
            dummy_track("r2.mp3", "rusrap", 92.0, 0.50, 0.48, 0.38),
            dummy_track("r3.mp3", "rusrap", 88.0, 0.52, 0.52, 0.42),
            dummy_track("mystery_techno.mp3", "Unknown Genre", 135.0, 0.84, 0.76, 0.84),
            dummy_track("mystery_rap.mp3", "Unknown Genre", 91.0, 0.51, 0.49, 0.40),
        ];

        let map = classify_library(&tracks);
        assert_eq!(map.get("mystery_techno.mp3"), Some(&StyleId::Techno));
        assert_eq!(map.get("mystery_rap.mp3"), Some(&StyleId::Rap));
    }
}
