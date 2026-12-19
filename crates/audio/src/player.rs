//! kira-backed playback engine: local files (mp3/ogg/flac/wav/mp4/m4a), play/pause/seek/volume.

use std::path::{Path, PathBuf};

use cpal::traits::{DeviceTrait, HostTrait};
use kira::backend::cpal::CpalBackendSettings;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::sound::{FromFileError, PlaybackState};
use kira::{AudioManager, AudioManagerSettings, Decibels, Tween};

use crate::effects::{render_effects_owned, Effects};
use crate::AudioError;

/// Information about the track that is currently loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackInfo {
    pub path: PathBuf,
    pub duration_secs: f64,
    pub sample_rate: u32,
}

/// Lists the names of all available audio output devices.
pub fn output_devices() -> Vec<String> {
    let host = cpal::default_host();
    match host.output_devices() {
        Ok(devices) => devices.filter_map(|d| d.name().ok()).collect(),
        Err(_) => Vec::new(),
    }
}

/// Linear amplitude (`0.0..=1.0`) to kira decibels, silenced below -60 dB.
pub(crate) fn amplitude_to_db(amplitude: f32) -> f32 {
    let amplitude = amplitude.clamp(0.0, 1.0);
    if amplitude <= 0.001 {
        Decibels::SILENCE.0
    } else {
        (20.0 * amplitude.log10()).max(Decibels::SILENCE.0)
    }
}

fn open_manager(device: Option<&str>) -> Result<AudioManager, String> {
    let host = cpal::default_host();
    let device = device.filter(|n| !n.is_empty()).and_then(|name| {
        host.output_devices()
            .ok()?
            .find(|d| d.name().map(|n| n == name).unwrap_or(false))
    });
    let settings = AudioManagerSettings {
        backend_settings: CpalBackendSettings {
            device,
            ..Default::default()
        },
        ..Default::default()
    };
    AudioManager::new(settings).map_err(|e| format!("аудиовыход недоступен: {e}"))
}

/// Decodes a local audio file completely into memory. Supported formats come
/// from kira/Symphonia: mp3, ogg, flac, wav, mp4/m4a (AAC).
pub(crate) fn decode_file(path: &Path) -> Result<StaticSoundData, AudioError> {
    StaticSoundData::from_file(path).map_err(|e| AudioError::Decode {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}

/// Audio ready for [`Player::play_prepared`]. Tracks without active effects
/// are streamed from disk by kira, so playback starts after reading only the
/// file header instead of decoding the whole track first. Tracks with active
/// effects are fully decoded and rendered offline on the worker thread.
pub enum PreparedAudio {
    /// Fully decoded (and, if needed, effect-processed) samples.
    Static(StaticSoundData),
    /// Header-parsed file streamed and decoded during playback.
    Streaming(StreamingSoundData<FromFileError>),
}

impl PreparedAudio {
    fn duration_secs(&self) -> f64 {
        match self {
            Self::Static(data) => data.duration().as_secs_f64(),
            Self::Streaming(stream) => stream.duration().as_secs_f64(),
        }
    }

    fn sample_rate(&self) -> u32 {
        match self {
            Self::Static(data) => data.sample_rate,
            // kira does not expose the streaming decoder's sample rate.
            Self::Streaming(_) => 0,
        }
    }
}

/// A prepared track, ready to be started on the audio thread. Produced by
/// [`prepare_file`] on a background worker so the UI thread never decodes
/// audio or renders effects.
pub struct PreparedTrack {
    /// Streamed or rendered audio data.
    pub audio: PreparedAudio,
    /// Metadata of the original (unprocessed) track.
    pub info: TrackInfo,
    /// Tempo factor of `audio` relative to the original track.
    pub tempo: f32,
    /// Effect settings applied to `audio`.
    pub effects: Effects,
}

/// Prepares `path` with `fx`. Without active effects the file is only opened
/// and its header parsed (kiра streams it during playback), so long tracks
/// start almost instantly. With active effects the file is decoded once and
/// rendered offline with a zero-copy fast path for gain/8D. Safe to call from
/// a worker thread: nothing here touches the audio device or the UI.
pub fn prepare_file(path: &Path, fx: &Effects) -> Result<PreparedTrack, AudioError> {
    let fx = fx.clone().sanitized();
    if !fx.is_active() {
        let stream = StreamingSoundData::from_file(path).map_err(|e| AudioError::Decode {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
        let info = TrackInfo {
            path: path.to_path_buf(),
            duration_secs: stream.duration().as_secs_f64(),
            sample_rate: 0,
        };
        return Ok(PreparedTrack {
            audio: PreparedAudio::Streaming(stream),
            info,
            tempo: 1.0,
            effects: fx,
        });
    }
    let data = decode_file(path)?;
    let info = TrackInfo {
        path: path.to_path_buf(),
        duration_secs: data.duration().as_secs_f64(),
        sample_rate: data.sample_rate,
    };
    let rendered = render_effects_owned(data, &fx)?;
    Ok(PreparedTrack {
        audio: PreparedAudio::Static(rendered),
        info,
        tempo: fx.tempo(),
        effects: fx,
    })
}

/// Playback handle for either static or streamed kira sounds.
enum SoundHandle {
    Static(StaticSoundHandle),
    Streaming(StreamingSoundHandle<FromFileError>),
}

impl SoundHandle {
    fn state(&self) -> PlaybackState {
        match self {
            Self::Static(handle) => handle.state(),
            Self::Streaming(handle) => handle.state(),
        }
    }

    fn position(&self) -> f64 {
        match self {
            Self::Static(handle) => handle.position(),
            Self::Streaming(handle) => handle.position(),
        }
    }

    fn pause(&mut self, tween: Tween) {
        match self {
            Self::Static(handle) => handle.pause(tween),
            Self::Streaming(handle) => handle.pause(tween),
        }
    }

    fn resume(&mut self, tween: Tween) {
        match self {
            Self::Static(handle) => handle.resume(tween),
            Self::Streaming(handle) => handle.resume(tween),
        }
    }

    fn stop(&mut self, tween: Tween) {
        match self {
            Self::Static(handle) => handle.stop(tween),
            Self::Streaming(handle) => handle.stop(tween),
        }
    }

    fn seek_to(&mut self, position: f64) {
        match self {
            Self::Static(handle) => handle.seek_to(position),
            Self::Streaming(handle) => handle.seek_to(position),
        }
    }

    fn set_volume(&mut self, volume: impl Into<kira::Value<Decibels>>, tween: Tween) {
        match self {
            Self::Static(handle) => handle.set_volume(volume, tween),
            Self::Streaming(handle) => handle.set_volume(volume, tween),
        }
    }
}

/// Music player. Never panics because of missing audio hardware: if no output
/// device can be opened, [`Player::error`] reports the problem and playback
/// calls return [`AudioError::NoOutput`].
pub struct Player {
    manager: Option<AudioManager>,
    handle: Option<SoundHandle>,
    device_name: Option<String>,
    error: Option<String>,
    volume: f32,
    muted: bool,
    duration: f64,
    sample_rate: u32,
    /// Playback tempo of the rendered audio relative to the original track
    /// (effects like slow/speed-up/nightcore change it).
    tempo: f32,
    effects: Effects,
    current_path: Option<PathBuf>,
}

impl Player {
    /// Creates a player on the given output device (`None` = system default).
    pub fn new(device: Option<&str>) -> Self {
        let mut player = Self {
            manager: None,
            handle: None,
            device_name: device.map(str::to_string),
            error: None,
            volume: 0.8,
            muted: false,
            duration: 0.0,
            sample_rate: 0,
            tempo: 1.0,
            effects: Effects::default(),
            current_path: None,
        };
        player.reopen(device);
        player
    }

    /// Re-opens the audio output, optionally on another device.
    pub fn reopen(&mut self, device: Option<&str>) {
        self.handle = None;
        self.device_name = device.map(str::to_string);
        match open_manager(device) {
            Ok(manager) => {
                self.manager = Some(manager);
                self.error = None;
            }
            Err(e) => {
                self.manager = None;
                self.error = Some(e);
            }
        }
    }

    /// The last audio-output problem, if any.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Selected device name (`None` = default).
    pub fn device_name(&self) -> Option<&str> {
        self.device_name.as_deref()
    }

    /// Loads, decodes (and renders the active effects) and starts playing a
    /// local file from the beginning. Blocking: for UI code use
    /// [`prepare_file`] on a worker thread followed by [`Player::play_prepared`].
    pub fn play_file(&mut self, path: &Path) -> Result<TrackInfo, AudioError> {
        let prepared = prepare_file(path, &self.effects)?;
        let info = prepared.info.clone();
        self.play_prepared(prepared, None, true)?;
        Ok(info)
    }

    /// Starts an already prepared track (optionally at `position`, possibly
    /// paused). This is cheap: the audio worker already decoded/rendered it
    /// (or opened a stream), so nothing blocking happens here.
    pub fn play_prepared(
        &mut self,
        prepared: PreparedTrack,
        position: Option<f64>,
        playing: bool,
    ) -> Result<(), AudioError> {
        self.play_audio(prepared.audio)?;
        // Display time stays in original-track time; `duration` excludes tails.
        self.duration = prepared.info.duration_secs;
        self.tempo = prepared.tempo;
        self.effects = prepared.effects;
        self.current_path = Some(prepared.info.path);
        if let Some(position) = position {
            self.seek_to(position);
        }
        if !playing {
            self.pause();
        }
        Ok(())
    }

    /// The effect settings currently in use.
    pub fn effects(&self) -> &Effects {
        &self.effects
    }

    /// Path of the loaded track (if any).
    pub fn current_path(&self) -> Option<&Path> {
        self.current_path.as_deref()
    }

    /// Changes the effects and, if a track is loaded, re-renders it on the fly
    /// keeping the playback position and pause state.
    pub fn set_effects(&mut self, fx: Effects) -> Result<(), AudioError> {
        let fx = fx.sanitized();
        if fx == self.effects {
            return Ok(());
        }
        self.effects = fx;
        let Some(path) = self.current_path.clone() else {
            return Ok(());
        };
        if !self.has_track() {
            return Ok(());
        }
        let was_playing = self.is_playing();
        let position = self.position();
        let prepared = prepare_file(&path, &self.effects)?;
        self.play_prepared(prepared, Some(position), was_playing)
    }

    /// Starts playing prepared audio, replacing the current sound.
    fn play_audio(&mut self, audio: PreparedAudio) -> Result<(), AudioError> {
        self.stop();
        self.duration = audio.duration_secs();
        self.sample_rate = audio.sample_rate();
        self.tempo = 1.0;
        let manager = self.manager.as_mut().ok_or_else(|| {
            AudioError::NoOutput(
                self.error
                    .clone()
                    .unwrap_or_else(|| "аудиовыход не инициализирован".to_string()),
            )
        })?;
        let handle = match audio {
            PreparedAudio::Static(data) => manager
                .play(data)
                .map(SoundHandle::Static)
                .map_err(|e| AudioError::Play(e.to_string()))?,
            PreparedAudio::Streaming(stream) => manager
                .play(stream)
                .map(SoundHandle::Streaming)
                .map_err(|e| AudioError::Play(e.to_string()))?,
        };
        self.handle = Some(handle);
        self.apply_volume();
        Ok(())
    }

    /// Stops playback and unloads the current sound.
    pub fn stop(&mut self) {
        if let Some(mut handle) = self.handle.take() {
            handle.stop(Tween::default());
        }
        self.duration = 0.0;
        self.tempo = 1.0;
        self.current_path = None;
    }

    /// Whether decoded audio is loaded (playing or paused).
    pub fn has_track(&self) -> bool {
        self.handle.is_some()
    }

    /// Whether audio is currently advancing.
    pub fn is_playing(&self) -> bool {
        self.handle
            .as_ref()
            .map(|h| matches!(h.state(), PlaybackState::Playing | PlaybackState::Resuming))
            .unwrap_or(false)
    }

    /// The loaded sound has reached its end (or was stopped) by itself.
    pub fn track_ended(&self) -> bool {
        self.handle
            .as_ref()
            .map(|h| h.state() == PlaybackState::Stopped)
            .unwrap_or(false)
    }

    pub fn pause(&mut self) {
        if !self.is_playing() {
            return;
        }
        if let Some(handle) = self.handle.as_mut() {
            handle.pause(Tween::default());
        }
    }

    pub fn resume(&mut self) {
        let paused = self
            .handle
            .as_ref()
            .map(|h| matches!(h.state(), PlaybackState::Paused | PlaybackState::Pausing))
            .unwrap_or(false);
        if !paused {
            return;
        }
        if let Some(handle) = self.handle.as_mut() {
            handle.resume(Tween::default());
        }
    }

    pub fn toggle_pause(&mut self) {
        if self.is_playing() {
            self.pause();
        } else {
            self.resume();
        }
    }

    /// Playback position in seconds, in original-track time.
    pub fn position(&self) -> f64 {
        let raw = self
            .handle
            .as_ref()
            .map(|h| h.position() * f64::from(self.tempo.max(0.05)))
            .unwrap_or(0.0);
        if self.duration > 0.0 {
            raw.clamp(0.0, self.duration)
        } else {
            raw.max(0.0)
        }
    }

    /// Duration of the current track in seconds (original-track time).
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Sample rate of the current sound.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Seeks to an absolute position in seconds.
    pub fn seek_to(&mut self, secs: f64) {
        let secs = secs.clamp(0.0, self.duration.max(0.0));
        if let Some(handle) = self.handle.as_mut() {
            handle.seek_to((secs / f64::from(self.tempo.max(0.05))).max(0.0));
        }
    }

    /// Seeks relative to the current position.
    pub fn seek_by(&mut self, delta_secs: f64) {
        let target = self.position() + delta_secs;
        self.seek_to(target);
    }

    /// Sets the volume, `0.0..=1.0`.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        self.apply_volume();
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.apply_volume();
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        self.apply_volume();
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Effective output amplitude (volume combined with mute).
    pub fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume
        }
    }

    fn apply_volume(&mut self) {
        let db = amplitude_to_db(self.effective_volume());
        if let Some(handle) = self.handle.as_mut() {
            handle.set_volume(db, Tween::default());
        }
    }

    /// The active audio manager, for tests or advanced use.
    pub fn manager(&self) -> Option<&AudioManager> {
        self.manager.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_conversion() {
        assert_eq!(amplitude_to_db(1.0), 0.0);
        assert_eq!(amplitude_to_db(0.0), -60.0);
        assert!((amplitude_to_db(0.5) - -6.02).abs() < 0.05);
    }

    fn write_test_wav(path: &Path, frames: usize, sample_rate: u32) {
        let data_len = (frames * 4) as u32;
        let mut bytes = Vec::with_capacity(44 + data_len as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&2u16.to_le_bytes()); // stereo
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..frames {
            let sample = ((i as f32 * 0.05).sin() * 12000.0) as i16;
            bytes.extend_from_slice(&sample.to_le_bytes());
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn prepare_file_streams_inactive_effects_and_decodes_active() {
        let path = std::env::temp_dir().join(format!(
            "mp-prepare-test-{}-{}.wav",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        write_test_wav(&path, 8000, 8000);

        let streamed = prepare_file(&path, &Effects::default()).unwrap();
        assert!(matches!(streamed.audio, PreparedAudio::Streaming(_)));
        assert!(
            (streamed.info.duration_secs - 1.0).abs() < 0.05,
            "duration {}",
            streamed.info.duration_secs
        );
        assert_eq!(streamed.tempo, 1.0);

        let fx = Effects {
            gain: 2.0,
            ..Effects::default()
        };
        let rendered = prepare_file(&path, &fx).unwrap();
        match &rendered.audio {
            PreparedAudio::Static(data) => assert_eq!(data.frames.len(), 8000),
            PreparedAudio::Streaming(_) => panic!("active effects must be rendered offline"),
        }
        let _ = std::fs::remove_file(path);
    }
}
