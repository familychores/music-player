//! kira-backed playback engine: local files (mp3/ogg/flac/wav), play/pause/seek/volume.

use std::path::{Path, PathBuf};

use cpal::traits::{DeviceTrait, HostTrait};
use kira::backend::cpal::CpalBackendSettings;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::sound::PlaybackState;
use kira::{AudioManager, AudioManagerSettings, Decibels, Tween};

use crate::effects::{render_effects, Effects};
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

/// Decodes a local audio file completely into memory.
pub(crate) fn decode_file(path: &Path) -> Result<StaticSoundData, AudioError> {
    StaticSoundData::from_file(path).map_err(|e| AudioError::Decode {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}

/// A fully decoded and effect-processed track, ready to be started on the
/// audio thread. Produced by [`prepare_file`] on a background worker so the
/// UI thread never decodes audio or renders effects.
pub struct PreparedTrack {
    /// Rendered audio data.
    pub data: StaticSoundData,
    /// Metadata of the original (unprocessed) track.
    pub info: TrackInfo,
    /// Tempo factor of `data` relative to the original track.
    pub tempo: f32,
    /// Effect settings rendered into `data`.
    pub effects: Effects,
}

/// Decodes `path` and renders `fx` into it. Safe to call from a worker thread:
/// nothing here touches the audio device or the UI.
pub fn prepare_file(path: &Path, fx: &Effects) -> Result<PreparedTrack, AudioError> {
    let fx = fx.clone().sanitized();
    let data = decode_file(path)?;
    let info = TrackInfo {
        path: path.to_path_buf(),
        duration_secs: data.duration().as_secs_f64(),
        sample_rate: data.sample_rate,
    };
    let rendered = render_effects(&data, &fx)?;
    Ok(PreparedTrack {
        data: rendered,
        info,
        tempo: fx.tempo(),
        effects: fx,
    })
}

/// Music player. Never panics because of missing audio hardware: if no output
/// device can be opened, [`Player::error`] reports the problem and playback
/// calls return [`AudioError::NoOutput`].
pub struct Player {
    manager: Option<AudioManager>,
    handle: Option<StaticSoundHandle>,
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
        self.play_prepared(&prepared, None, true)?;
        Ok(prepared.info)
    }

    /// Starts an already prepared track (optionally at `position`, possibly
    /// paused). This is cheap: no decoding or effect rendering happens here.
    pub fn play_prepared(
        &mut self,
        prepared: &PreparedTrack,
        position: Option<f64>,
        playing: bool,
    ) -> Result<(), AudioError> {
        self.play_data(prepared.data.clone())?;
        // Display time stays in original-track time; `duration` excludes tails.
        self.duration = prepared.info.duration_secs;
        self.tempo = prepared.tempo;
        self.effects = prepared.effects.clone();
        self.current_path = Some(prepared.info.path.clone());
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
        let data = decode_file(&path)?;
        let rendered = render_effects(&data, &self.effects)?;
        self.play_data(rendered)?;
        self.duration = data.duration().as_secs_f64();
        self.tempo = self.effects.tempo();
        self.current_path = Some(path);
        self.seek_to(position);
        if !was_playing {
            self.pause();
        }
        Ok(())
    }

    /// Starts playing already decoded data, replacing the current sound.
    pub(crate) fn play_data(&mut self, data: StaticSoundData) -> Result<(), AudioError> {
        self.stop();
        self.duration = data.duration().as_secs_f64();
        self.sample_rate = data.sample_rate;
        self.tempo = 1.0;
        let manager = self.manager.as_mut().ok_or_else(|| {
            AudioError::NoOutput(
                self.error
                    .clone()
                    .unwrap_or_else(|| "аудиовыход не инициализирован".to_string()),
            )
        })?;
        let handle = manager
            .play(data)
            .map_err(|e| AudioError::Play(e.to_string()))?;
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
}
