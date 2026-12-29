//! Harmonic & BPM-aware DJ set planner.
//! Orders a pool of tracks from a chosen style into a smooth, non-repetitive mix sequence.

use crate::library::db::TrackRecord;
use super::profiles::StyleProfile;

/// Parse Camelot key like "8A" or "12B" into (number 1..=12, is_major).
fn parse_camelot(key: &str) -> Option<(i32, bool)> {
    let trimmed = key.trim().to_uppercase();
    if trimmed.len() < 2 {
        return None;
    }
    let last = trimmed.chars().last()?;
    let is_major = match last {
        'A' => false,
        'B' => true,
        _ => return None,
    };
    let num: i32 = trimmed[..trimmed.len() - 1].parse().ok()?;
    if (1..=12).contains(&num) {
        Some((num, is_major))
    } else {
        None
    }
}

/// Harmonic compatibility score in [0.0, 1.0] using the Camelot wheel.
pub fn camelot_score(key_a: &str, key_b: &str) -> f64 {
    camelot_score_parsed(parse_camelot(key_a), parse_camelot(key_b))
}

fn camelot_score_parsed(a: Option<(i32, bool)>, b: Option<(i32, bool)>) -> f64 {
    let (Some((na, ma)), Some((nb, mb))) = (a, b) else {
        return 0.5;
    };
    let diff = ((na - nb).rem_euclid(12)).min((nb - na).rem_euclid(12));
    if diff == 0 && ma == mb {
        1.0
    } else if diff == 1 && ma == mb {
        0.92
    } else if diff == 0 && ma != mb {
        0.86
    } else if diff == 2 && ma == mb {
        0.65
    } else if diff == 1 && ma != mb {
        0.55
    } else {
        0.18
    }
}

/// BPM compatibility score in [0.0, 1.0], accounting for exact and half/double-time matches.
pub fn bpm_score(bpm_a: f64, bpm_b: f64) -> f64 {
    if bpm_a <= 30.0 || bpm_b <= 30.0 {
        return 0.5;
    }
    let ratios = [bpm_b / bpm_a, (bpm_b * 2.0) / bpm_a, (bpm_b * 0.5) / bpm_a];
    let min_pct = ratios
        .iter()
        .map(|r| (r - 1.0).abs())
        .fold(f64::INFINITY, f64::min);

    if min_pct <= 0.02 {
        1.0
    } else if min_pct <= 0.06 {
        1.0 - (min_pct - 0.02) / 0.04 * 0.25
    } else if min_pct <= 0.14 {
        0.75 - (min_pct - 0.06) / 0.08 * 0.55
    } else {
        0.10
    }
}

fn next_rand(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    ((*state >> 11) as f64) / ((1u64 << 53) as f64)
}

/// Score a candidate track against the previous track.
fn score_transition(
    prev: &TrackRecord,
    prev_camelot: Option<(i32, bool)>,
    prev_artist: &str,
    cand: &TrackRecord,
    cand_camelot: Option<(i32, bool)>,
    cand_artist: &str,
    target_energy: f64,
    beat_sync: bool,
    rng: &mut u64,
) -> f64 {
    let harm = camelot_score_parsed(prev_camelot, cand_camelot);
    let tempo = bpm_score(prev.bpm, cand.bpm);
    let energy_fit = 1.0 - (cand.energy as f64 - target_energy).abs().clamp(0.0, 1.0);
    let timbre_fit = 1.0
        - ((prev.brightness - cand.brightness).abs() as f64 * 0.5
            + (prev.bass_ratio - cand.bass_ratio).abs() as f64 * 0.5)
            .clamp(0.0, 1.0);

    let same_artist_penalty =
        if !prev_artist.is_empty() && prev_artist != "unknown artist" && cand_artist == prev_artist {
            -0.85
        } else {
            0.0
        };

    // Slight randomness so re-launching the same style card gives a fresh set
    let variety = next_rand(rng) * 0.08;

    let base = if beat_sync {
        0.38 * harm + 0.36 * tempo + 0.14 * energy_fit + 0.12 * timbre_fit
    } else {
        0.32 * harm + 0.22 * tempo + 0.26 * energy_fit + 0.20 * timbre_fit
    };
    base + same_artist_penalty + variety
}

/// Bucket index for Camelot wheel keys: 0..24 for valid keys, 24 for unknown.
fn camelot_bucket(key: Option<(i32, bool)>) -> usize {
    match key {
        Some((num, is_major)) => ((num - 1) as usize) + if is_major { 12 } else { 0 },
        None => 24,
    }
}

/// Return compatible Camelot bucket IDs (same, +/-1, relative major/minor).
fn compatible_buckets(key: Option<(i32, bool)>) -> [usize; 5] {
    match key {
        Some((num, is_major)) => {
            let n = (num - 1) as usize;
            let base = if is_major { 12 } else { 0 };
            let rel_base = if is_major { 0 } else { 12 };
            let prev_n = (n + 11) % 12;
            let next_n = (n + 1) % 12;
            [base + n, base + prev_n, base + next_n, rel_base + n, 24]
        }
        None => [24, 0, 12, 6, 18],
    }
}

/// Plan a DJ-ordered sequence of tracks from `pool` tailored to `profile`.
/// Uses harmonic Camelot matching, BPM continuity, gentle sinusoidal energy waves,
/// and anti-repetition of artists. Uses Camelot bucketing when the pool exceeds 256 tracks.
pub fn plan_mix_queue(pool: &[TrackRecord], profile: &StyleProfile, seed: u64) -> Vec<TrackRecord> {
    if pool.len() <= 1 {
        return pool.to_vec();
    }

    let mut rng = if seed == 0 { 0x9E3779B97F4A7C15 } else { seed };
    let prepared: Vec<(Option<(i32, bool)>, String)> = pool
        .iter()
        .map(|t| (parse_camelot(&t.key_signature), t.artist.trim().to_lowercase()))
        .collect();

    // Pick opening track: prefer tracks inside the style's BPM sweet spot with moderate warmup energy
    let mut best_first_idx = 0usize;
    let mut best_first_score = f64::NEG_INFINITY;
    for (idx, t) in pool.iter().enumerate() {
        let in_bpm = if t.bpm >= profile.target_bpm_min && t.bpm <= profile.target_bpm_max {
            1.0
        } else {
            0.4
        };
        let warmup = 1.0 - (t.energy as f64 - 0.55).abs();
        let jitter = next_rand(&mut rng) * 0.35;
        let score = in_bpm * 0.5 + warmup * 0.3 + jitter;
        if score > best_first_score {
            best_first_score = score;
            best_first_idx = idx;
        }
    }

    let total = pool.len();
    let mut ordered_indices: Vec<usize> = Vec::with_capacity(total);
    ordered_indices.push(best_first_idx);

    if total <= 256 {
        let mut remaining: Vec<usize> = (0..total).filter(|&i| i != best_first_idx).collect();
        while !remaining.is_empty() {
            let prev_idx = *ordered_indices.last().unwrap();
            let prev = &pool[prev_idx];
            let (prev_camelot, prev_artist) = &prepared[prev_idx];
            let step = ordered_indices.len();
            let target_energy = 0.55 + 0.25 * (step as f64 * std::f64::consts::PI / 4.0).sin();

            let mut best_pos = 0usize;
            let mut best_score = f64::NEG_INFINITY;
            for (pos, &idx) in remaining.iter().enumerate() {
                let (cand_camelot, cand_artist) = &prepared[idx];
                let score = score_transition(
                    prev,
                    *prev_camelot,
                    prev_artist,
                    &pool[idx],
                    *cand_camelot,
                    cand_artist,
                    target_energy,
                    profile.beat_sync,
                    &mut rng,
                );
                if score > best_score {
                    best_score = score;
                    best_pos = pos;
                }
            }
            ordered_indices.push(remaining.swap_remove(best_pos));
        }
    } else {
        // Large pool: bucket remaining indices by Camelot key and sample up to 96 candidates/step
        const SAMPLE_CAP: usize = 96;
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); 25];
        for (idx, (camelot, _)) in prepared.iter().enumerate() {
            if idx != best_first_idx {
                buckets[camelot_bucket(*camelot)].push(idx);
            }
        }

        while ordered_indices.len() < total {
            let prev_idx = *ordered_indices.last().unwrap();
            let prev = &pool[prev_idx];
            let (prev_camelot, prev_artist) = &prepared[prev_idx];
            let step = ordered_indices.len();
            let target_energy = 0.55 + 0.25 * (step as f64 * std::f64::consts::PI / 4.0).sin();

            let mut best_bucket = usize::MAX;
            let mut best_pos = 0usize;
            let mut best_score = f64::NEG_INFINITY;
            let mut evaluated = 0usize;

            for b in compatible_buckets(*prev_camelot) {
                let list = &buckets[b];
                if list.is_empty() {
                    continue;
                }
                let take = list.len().min(SAMPLE_CAP.saturating_sub(evaluated).max(16));
                let stride = (list.len() / take).max(1);
                let start = ((next_rand(&mut rng) * list.len() as f64) as usize) % list.len();
                for k in 0..take {
                    let pos = (start + k * stride) % list.len();
                    let idx = list[pos];
                    let (cand_camelot, cand_artist) = &prepared[idx];
                    let score = score_transition(
                        prev,
                        *prev_camelot,
                        prev_artist,
                        &pool[idx],
                        *cand_camelot,
                        cand_artist,
                        target_energy,
                        profile.beat_sync,
                        &mut rng,
                    );
                    if score > best_score {
                        best_score = score;
                        best_bucket = b;
                        best_pos = pos;
                    }
                    evaluated += 1;
                }
                if evaluated >= SAMPLE_CAP {
                    break;
                }
            }

            if best_bucket == usize::MAX {
                for (b, list) in buckets.iter().enumerate() {
                    if !list.is_empty() {
                        let start =
                            ((next_rand(&mut rng) * list.len() as f64) as usize) % list.len();
                        let take = list.len().min(32);
                        for k in 0..take {
                            let pos = (start + k) % list.len();
                            let idx = list[pos];
                            let (cand_camelot, cand_artist) = &prepared[idx];
                            let score = score_transition(
                                prev,
                                *prev_camelot,
                                prev_artist,
                                &pool[idx],
                                *cand_camelot,
                                cand_artist,
                                target_energy,
                                profile.beat_sync,
                                &mut rng,
                            );
                            if score > best_score {
                                best_score = score;
                                best_bucket = b;
                                best_pos = pos;
                            }
                        }
                        break;
                    }
                }
            }

            if best_bucket == usize::MAX {
                break;
            }
            ordered_indices.push(buckets[best_bucket].swap_remove(best_pos));
        }
    }

    ordered_indices.into_iter().map(|i| pool[i].clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mix::profiles::{profile_for, StyleId};

    fn track(path: &str, artist: &str, bpm: f64, key: &str, energy: f32) -> TrackRecord {
        TrackRecord {
            file_path: path.to_string(),
            title: path.to_string(),
            artist: artist.to_string(),
            genre: "Techno".to_string(),
            mood: "dark".to_string(),
            bpm,
            key_signature: key.to_string(),
            duration_sec: 240.0,
            waveform: vec![],
            size: 1,
            mod_time: 1,
            beat_offset_sec: 0.0,
            mix_in_sec: 0.0,
            mix_out_sec: 225.0,
            loudness_db: -12.0,
            energy,
            bass_ratio: 0.7,
            brightness: 0.5,
            percussiveness: 0.8,
        }
    }

    #[test]
    fn test_camelot_wheel_scores() {
        assert!((camelot_score("8A", "8A") - 1.0).abs() < 1e-6);
        assert!(camelot_score("8A", "9A") > 0.9);
        assert!(camelot_score("12A", "1A") > 0.9);
        assert!(camelot_score("8A", "8B") > 0.8);
        assert!(camelot_score("8A", "2B") < 0.3);
    }

    #[test]
    fn test_bpm_half_time_and_exact() {
        assert!((bpm_score(130.0, 130.0) - 1.0).abs() < 1e-6);
        assert!((bpm_score(85.0, 170.0) - 1.0).abs() < 1e-6);
        assert!(bpm_score(128.0, 132.0) > 0.8);
        assert!(bpm_score(90.0, 140.0) < 0.2);
    }

    #[test]
    fn test_planner_avoids_back_to_back_artist_and_keeps_all_tracks() {
        let pool = vec![
            track("a1.mp3", "Alpha", 130.0, "8A", 0.6),
            track("a2.mp3", "Alpha", 130.0, "8A", 0.6),
            track("b1.mp3", "Beta", 131.0, "9A", 0.65),
            track("c1.mp3", "Gamma", 132.0, "9A", 0.7),
        ];
        let plan = plan_mix_queue(&pool, profile_for(StyleId::Techno), 42);
        assert_eq!(plan.len(), 4);
        for w in plan.windows(2) {
            assert_ne!(w[0].artist, w[1].artist);
        }
    }

    #[test]
    fn test_large_pool_bucketed_planner_keeps_all_tracks() {
        let pool: Vec<TrackRecord> = (0..400)
            .map(|i| {
                let key_num = (i % 12) + 1;
                let letter = if i % 2 == 0 { 'A' } else { 'B' };
                track(
                    &format!("t_{i}.mp3"),
                    &format!("Artist_{}", i % 40),
                    120.0 + (i % 20) as f64,
                    &format!("{key_num}{letter}"),
                    0.4 + ((i % 6) as f32) * 0.1,
                )
            })
            .collect();
        let plan = plan_mix_queue(&pool, profile_for(StyleId::Techno), 1337);
        assert_eq!(plan.len(), 400);
        let unique: std::collections::HashSet<&str> =
            plan.iter().map(|t| t.file_path.as_str()).collect();
        assert_eq!(unique.len(), 400);
    }
}
