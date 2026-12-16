//! Lightweight tempo (BPM) estimation from energy onsets.
//!
//! The cat's dance is chosen from the estimated tempo. This is a small
//! autocorrelation estimator, not a full beat tracker: it works well on music
//! with a clear pulse and returns `None` for silence / speech-like material.

use std::path::Path;

use kira::sound::static_sound::StaticSoundData;

use crate::player::decode_file;

/// Tempo search range.
const MIN_BPM: f64 = 60.0;
const MAX_BPM: f64 = 180.0;
/// Analysis hop (seconds).
const HOP_SECS: f64 = 0.010;
/// Only the first two minutes are analysed.
const MAX_SECONDS: usize = 120;
/// Shortest track that can be analysed.
const MIN_SECONDS: usize = 2;

/// Estimates the tempo of a local audio file in BPM.
/// Returns `None` if the file cannot be decoded, is too short or has no pulse.
pub fn estimate_bpm(path: &Path) -> Option<f32> {
    let data = decode_file(path).ok()?;
    estimate_bpm_of(&data)
}

/// Same as [`estimate_bpm`] for already decoded data.
pub fn estimate_bpm_of(data: &StaticSoundData) -> Option<f32> {
    let sample_rate = data.sample_rate;
    if sample_rate == 0 || data.frames.is_empty() {
        return None;
    }
    let hop = ((f64::from(sample_rate) * HOP_SECS).round() as usize).max(1);
    let max_frames = (sample_rate as usize).saturating_mul(MAX_SECONDS);
    let frames = &data.frames[..data.frames.len().min(max_frames)];
    if frames.len() < hop * MIN_SECONDS * 10 {
        return None;
    }
    let hop_count = frames.len() / hop;

    // RMS energy per hop.
    let mut energy = Vec::with_capacity(hop_count);
    for chunk in frames.chunks_exact(hop) {
        let mut sum = 0.0_f64;
        for frame in chunk {
            let mono = f64::from(frame.left + frame.right) * 0.5;
            sum += mono * mono;
        }
        energy.push((sum / hop as f64).sqrt());
    }

    // Positive energy differences = onsets.
    let mut onsets = Vec::with_capacity(energy.len());
    let mut previous = energy[0];
    for &e in &energy[1..] {
        onsets.push((e - previous).max(0.0));
        previous = e;
    }
    let peak = onsets.iter().copied().fold(0.0_f64, f64::max);
    if peak < 1e-4 {
        return None;
    }
    for value in &mut onsets {
        *value /= peak;
    }

    let hop_secs = hop as f64 / f64::from(sample_rate);
    let min_lag = (60.0 / (MAX_BPM * hop_secs)).round().max(1.0) as usize;
    let max_lag = ((60.0 / (MIN_BPM * hop_secs)).round() as usize).min(onsets.len() / 2);
    if min_lag >= max_lag {
        return None;
    }

    // Autocorrelation over lags that correspond to 60..180 BPM.
    let mut scores = Vec::with_capacity(max_lag - min_lag + 1);
    for lag in min_lag..=max_lag {
        let pairs = onsets.len() - lag;
        let mut sum = 0.0_f64;
        for i in 0..pairs {
            sum += onsets[i] * onsets[i + lag];
        }
        scores.push((lag, sum / pairs as f64));
    }
    let mean = scores.iter().map(|(_, s)| *s).sum::<f64>() / scores.len() as f64;
    // Strict `>` keeps the first (fastest) lag on ties, avoiding half-tempo flips.
    let mut best_lag = min_lag;
    let mut best_score = -1.0_f64;
    for &(lag, score) in &scores {
        if score > best_score {
            best_score = score;
            best_lag = lag;
        }
    }
    if best_score <= 1e-5 || best_score < mean * 1.8 {
        return None;
    }
    let bpm = 60.0 / (best_lag as f64 * hop_secs);
    let bpm = bpm.clamp(MIN_BPM, MAX_BPM);
    Some(bpm as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::sound::static_sound::StaticSoundSettings;
    use kira::Frame;
    use std::sync::Arc;

    fn click_track(bpm: f64, seconds: f64) -> StaticSoundData {
        let sample_rate = 8000u32;
        let total = (f64::from(sample_rate) * seconds) as usize;
        let mut frames = vec![Frame::ZERO; total];
        let period = (f64::from(sample_rate) * 60.0 / bpm) as usize;
        let click_len = sample_rate as usize / 100; // 10 ms
        let mut pos = 0usize;
        while pos + click_len < total {
            for frame in &mut frames[pos..pos + click_len] {
                *frame = Frame::new(0.9, 0.9);
            }
            pos += period;
        }
        StaticSoundData {
            sample_rate,
            frames: Arc::from(frames),
            settings: StaticSoundSettings::default(),
            slice: None,
        }
    }

    #[test]
    fn detects_click_tracks() {
        for bpm in [90.0_f64, 120.0, 150.0] {
            let data = click_track(bpm, 30.0);
            let estimated = estimate_bpm_of(&data).expect("tempo detected");
            assert!(
                (estimated - bpm as f32).abs() < 4.0,
                "expected {bpm}, got {estimated}"
            );
        }
    }

    #[test]
    fn silence_and_short_tracks_have_no_tempo() {
        let silent = StaticSoundData {
            sample_rate: 8000,
            frames: Arc::from(vec![Frame::ZERO; 8000 * 5]),
            settings: StaticSoundSettings::default(),
            slice: None,
        };
        assert!(estimate_bpm_of(&silent).is_none());
        let short = StaticSoundData {
            sample_rate: 8000,
            frames: Arc::from(vec![Frame::new(0.5, 0.5); 4000]),
            settings: StaticSoundSettings::default(),
            slice: None,
        };
        assert!(estimate_bpm_of(&short).is_none());
    }
}
