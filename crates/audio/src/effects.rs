//! Effect chain for the audio crate.
//!
//! kira plays (and decodes) the sound; the effects themselves come from
//! `vf_audio-fx` (which works on `vf_audio_player::Source`). When at least one
//! effect is active, the decoded frames are rendered offline through the
//! `vf_audio-fx` chain and the result is played as a normal kira sound:
//!
//! * `gain`        → `vf_audio_fx::SourceExt::gain`
//! * `bass_boost`  → `vf_audio_fx::Eq::bass_boost` (low shelf +6 dB below 120 Hz)
//! * `slow` / `speed_up` / `nightcore` → `time_stretch` / `stretch`
//! * `reverb`      → `vf_audio_fx::Reverb::hall`
//! * `echo`        → `vf_audio_fx::SourceExt::echo`
//! * `8D`          → our own `map` closure (rotating pan with an 8 second revolution)

use std::f64::consts::TAU;
use std::time::Duration;

use kira::sound::static_sound::StaticSoundData;
use kira::Frame;
use serde::{Deserialize, Serialize};
use vf_audio::buf::InterleavedMut;
use vf_audio::{ChannelLayout, Sound};
use vf_audio_fx::{Eq, Reverb, SourceExt};
use vf_audio_player::{SoundSource, Source};

use crate::AudioError;

/// Playback speed presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpeedMode {
    #[default]
    Normal,
    /// 0.8x tempo, pitch kept.
    Slow,
    /// 1.25x tempo, pitch kept.
    SpeedUp,
    /// 1.25x tempo and 1.25x pitch.
    Nightcore,
}

impl SpeedMode {
    pub const ALL: [SpeedMode; 4] = [
        SpeedMode::Normal,
        SpeedMode::Slow,
        SpeedMode::SpeedUp,
        SpeedMode::Nightcore,
    ];

    /// UI label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Обычная",
            Self::Slow => "Slow (0.8x)",
            Self::SpeedUp => "Speed up (1.25x)",
            Self::Nightcore => "Nightcore",
        }
    }

    /// Tempo factor (playback speed relative to the original).
    pub fn tempo(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Slow => 0.8,
            Self::SpeedUp | Self::Nightcore => 1.25,
        }
    }

    /// Pitch factor.
    pub fn pitch(self) -> f32 {
        match self {
            Self::Nightcore => 1.25,
            _ => 1.0,
        }
    }
}

/// Persistent effect settings ("выбираются в сессии, сохраняются").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// Additional gain applied by the chain, `0.0..=2.0` (1.0 = unchanged).
    pub gain: f32,
    /// +6 dB low shelf below 120 Hz.
    pub bass_boost: bool,
    /// Slow / speed up / nightcore preset.
    pub speed: SpeedMode,
    /// Concert hall reverb.
    pub reverb: bool,
    /// Feedback echo (300 ms, 35% feedback).
    pub echo: bool,
    /// Rotating stereo pan.
    pub eight_d: bool,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            gain: 1.0,
            bass_boost: false,
            speed: SpeedMode::Normal,
            reverb: false,
            echo: false,
            eight_d: false,
        }
    }
}

impl Effects {
    /// Clamps numeric values into their valid ranges.
    pub fn sanitized(mut self) -> Self {
        self.gain = if self.gain.is_finite() {
            self.gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self
    }

    /// Whether any effect would change the sound.
    pub fn is_active(&self) -> bool {
        (self.gain - 1.0).abs() > 0.001
            || self.bass_boost
            || self.speed != SpeedMode::Normal
            || self.reverb
            || self.echo
            || self.eight_d
    }

    /// Tempo factor of the rendered audio relative to the original track.
    pub fn tempo(&self) -> f32 {
        self.speed.tempo()
    }

    /// Resets everything to "no effects".
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Remaining echo / reverb tail kept after the source ends, seconds.
const MAX_TAIL_SECS: usize = 12;
/// Frames rendered per `fill` call.
const CHUNK_FRAMES: usize = 2048;

/// Builds the 8D panning closure: one full left→right→left revolution every
/// 8 seconds, constant-power pan law, with a gentle tremolo.
fn eight_d_map(sample_rate: u32) -> impl FnMut(&mut [f32]) + Send + 'static {
    let sr = f64::from(sample_rate.max(1));
    let mut frame_index: u64 = 0;
    move |frame: &mut [f32]| {
        let t = frame_index as f64 / sr;
        frame_index += 1;
        if frame.len() < 2 {
            return;
        }
        let angle = TAU / 8.0 * t;
        let pan = (angle.sin() * 0.85) as f32; // -0.85 (left) ..= 0.85 (right)
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let wobble = 0.92 + 0.08 * (2.0 * angle).cos() as f32;
        let norm = std::f32::consts::SQRT_2 * wobble;
        frame[0] *= theta.cos() * norm;
        frame[1] *= theta.sin() * norm;
        // Extra channels (not produced by our stereo sources) fade out.
        for extra in &mut frame[2..] {
            *extra *= 0.5 * wobble;
        }
    }
}

/// Applies `fx` to already decoded stereo kira sound data and returns the
/// processed sound. With no active effects the input is returned unchanged.
pub fn render_effects(data: &StaticSoundData, fx: &Effects) -> Result<StaticSoundData, AudioError> {
    let fx = fx.clone().sanitized();
    if !fx.is_active() {
        return Ok(data.clone());
    }
    let sample_rate = data.sample_rate.max(1);
    let frames = &data.frames;
    if frames.is_empty() {
        return Err(AudioError::Effects("пустой звук".to_string()));
    }

    // kira Frame (left, right) → vf_audio interleaved stereo samples.
    let mut samples = Vec::with_capacity(frames.len() * 2);
    for f in frames.iter() {
        samples.push(f.left);
        samples.push(f.right);
    }
    let sound = Sound::new(sample_rate, ChannelLayout::STEREO, samples);

    // Build the chain step by step; box between steps because every effect
    // changes the concrete source type.
    let mut chain: Box<dyn Source> = Box::new(SoundSource::new(sound));
    if fx.speed != SpeedMode::Normal {
        chain = Box::new(chain.stretch(fx.speed.tempo(), fx.speed.pitch()));
    }
    if fx.bass_boost {
        chain = Box::new(chain.eq(Eq::bass_boost()));
    }
    if fx.reverb {
        chain = Box::new(chain.reverb(Reverb::hall().wet(0.4)));
    }
    if fx.echo {
        chain = Box::new(chain.echo(Duration::from_millis(300), 0.35, 0.35));
    }
    if (fx.gain - 1.0).abs() > 0.001 {
        chain = Box::new(chain.gain(fx.gain));
    }
    if fx.eight_d {
        chain = Box::new(chain.map(eight_d_map(sample_rate)));
    }

    // Render the whole chain into kira frames (including reverb/echo tails).
    let max_frames = frames.len() + MAX_TAIL_SECS * sample_rate as usize;
    let mut out: Vec<Frame> = Vec::with_capacity(frames.len() + sample_rate as usize * 2);
    let mut buf = vec![0.0_f32; CHUNK_FRAMES * 2];
    let mut total = 0usize;
    loop {
        buf.fill(0.0);
        let mut view = InterleavedMut::new(2, &mut buf);
        let n = chain.fill(&mut view);
        let (pairs, _) = buf[..n * 2].as_chunks::<2>();
        for pair in pairs {
            out.push(Frame::new(
                pair[0].clamp(-1.0, 1.0),
                pair[1].clamp(-1.0, 1.0),
            ));
        }
        total += n;
        if n < CHUNK_FRAMES || total >= max_frames {
            break;
        }
    }
    if out.is_empty() {
        return Err(AudioError::Effects(
            "пустой результат обработки".to_string(),
        ));
    }

    Ok(StaticSoundData {
        sample_rate,
        frames: out.into(),
        settings: data.settings,
        slice: None,
    })
}

/// Applies `fx` to owned kira sound data, avoiding a clone when no effect is
/// active and using a direct single-pass loop when only gain and/or 8D are
/// enabled (no tempo/bass/reverb/echo chain needed).
pub fn render_effects_owned(
    mut data: StaticSoundData,
    fx: &Effects,
) -> Result<StaticSoundData, AudioError> {
    let fx = fx.clone().sanitized();
    if !fx.is_active() {
        return Ok(data);
    }
    let direct_only = fx.speed == SpeedMode::Normal && !fx.bass_boost && !fx.reverb && !fx.echo;
    if !direct_only {
        return render_effects(&data, &fx);
    }
    let gain = if (fx.gain - 1.0).abs() > 0.001 {
        fx.gain
    } else {
        1.0
    };
    let apply = |frames: &mut [Frame]| {
        let sr = f64::from(data.sample_rate.max(1));
        for (index, frame) in frames.iter_mut().enumerate() {
            let mut left = frame.left * gain;
            let mut right = frame.right * gain;
            if fx.eight_d {
                let t = index as f64 / sr;
                let angle = TAU / 8.0 * t;
                let pan = (angle.sin() * 0.85) as f32;
                let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
                let wobble = 0.92 + 0.08 * (2.0 * angle).cos() as f32;
                let norm = std::f32::consts::SQRT_2 * wobble;
                left *= theta.cos() * norm;
                right *= theta.sin() * norm;
            }
            *frame = Frame::new(left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0));
        }
    };
    match std::sync::Arc::get_mut(&mut data.frames) {
        Some(frames) => apply(frames),
        None => {
            let mut frames = data.frames.to_vec();
            apply(&mut frames);
            data.frames = frames.into();
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kira::sound::static_sound::StaticSoundSettings;

    fn tone(frames: usize, sample_rate: u32) -> StaticSoundData {
        let data: Vec<Frame> = (0..frames)
            .map(|i| {
                let v = (i as f32 / 20.0).sin() * 0.5;
                Frame::new(v, v)
            })
            .collect();
        StaticSoundData {
            sample_rate,
            frames: data.into(),
            settings: StaticSoundSettings::default(),
            slice: None,
        }
    }

    #[test]
    fn inactive_effects_return_input_unchanged() {
        let data = tone(1000, 8000);
        let out = render_effects(&data, &Effects::default()).unwrap();
        assert_eq!(out.frames.len(), data.frames.len());
    }

    #[test]
    fn gain_doubles_amplitude() {
        let data = tone(4000, 8000);
        let fx = Effects {
            gain: 2.0,
            ..Effects::default()
        };
        let out = render_effects(&data, &fx).unwrap();
        let peak_in = data
            .frames
            .iter()
            .map(|f| f.left.abs())
            .fold(0.0_f32, f32::max);
        let peak_out = out
            .frames
            .iter()
            .map(|f| f.left.abs())
            .fold(0.0_f32, f32::max);
        assert!(peak_out > peak_in * 1.5, "in={peak_in} out={peak_out}");
    }

    #[test]
    fn eight_d_alternates_channels() {
        let data = tone(8000 * 8, 8000);
        let fx = Effects {
            eight_d: true,
            ..Effects::default()
        };
        let out = render_effects(&data, &fx).unwrap();
        // First half revolution (0..4 s): right channel louder; second half (4..8 s): left louder.
        let energy = |range: std::ops::Range<usize>, ch: u8| -> f32 {
            out.frames[range]
                .iter()
                .map(|f| {
                    if ch == 0 {
                        f.left * f.left
                    } else {
                        f.right * f.right
                    }
                })
                .sum()
        };
        let early = 0..8000; // 0..1 s
        let late = 40000..48000; // 5..6 s
        assert!(energy(early.clone(), 1) > energy(early, 0));
        assert!(energy(late.clone(), 0) > energy(late, 1));
    }

    #[test]
    fn reverb_extends_tail() {
        let data = tone(4000, 8000);
        let fx = Effects {
            reverb: true,
            ..Effects::default()
        };
        let out = render_effects(&data, &fx).unwrap();
        assert!(out.frames.len() > data.frames.len());
    }

    #[test]
    fn nightcore_shortens_output() {
        let data = tone(8000 * 4, 8000);
        let fx = Effects {
            speed: SpeedMode::Nightcore,
            ..Effects::default()
        };
        let out = render_effects(&data, &fx).unwrap();
        assert!(out.frames.len() < data.frames.len(), "{}", out.frames.len());
        assert!(out.frames.len() > data.frames.len() / 2);
    }

    #[test]
    fn owned_inactive_is_zero_copy_and_direct_matches_chain() {
        let data = tone(4000, 8000);
        let original = data.frames.clone();
        let out = render_effects_owned(data.clone(), &Effects::default()).unwrap();
        assert!(std::sync::Arc::ptr_eq(&original, &out.frames));

        let fx = Effects {
            gain: 1.4,
            eight_d: true,
            ..Effects::default()
        };
        let chain = render_effects(&data, &fx).unwrap();
        let direct = render_effects_owned(data, &fx).unwrap();
        assert_eq!(chain.frames.len(), direct.frames.len());
        for (a, b) in chain.frames.iter().zip(direct.frames.iter()) {
            assert!((a.left - b.left).abs() < 1e-4, "{a:?} vs {b:?}");
            assert!((a.right - b.right).abs() < 1e-4, "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn effects_roundtrip_toml() {
        let fx = Effects {
            gain: 1.3,
            bass_boost: true,
            speed: SpeedMode::Slow,
            reverb: true,
            echo: true,
            eight_d: true,
        };
        let text = toml::to_string(&fx).unwrap();
        let back: Effects = toml::from_str(&text).unwrap();
        assert_eq!(fx, back);
        assert!(fx.is_active());
        assert_eq!(fx.tempo(), 0.8);
    }
}
