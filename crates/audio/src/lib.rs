//! Audio playback for the music player.
//!
//! * [`Player`] wraps kira: decoding of mp3/ogg/flac/wav/mp4/m4a files and playback
//!   control (play/pause/seek/volume/mute).
//! * [`Queue`] is the playlist model.
//! * [`Effects`] / [`render_effects`] are the vf_audio-fx chain (stage 4).

pub mod effects;
pub mod queue;

mod bpm;

mod player;

pub use bpm::{estimate_bpm, estimate_bpm_of};
pub use effects::{render_effects, render_effects_owned, Effects, SpeedMode};
pub use player::{output_devices, prepare_file, Player, PreparedAudio, PreparedTrack, TrackInfo};
pub use queue::{is_supported_audio, Queue, SUPPORTED_EXTENSIONS};

use std::fmt;
use std::path::PathBuf;

/// Errors reported by the audio crate. Messages are user-facing (Russian).
#[derive(Debug)]
pub enum AudioError {
    /// No audio output device could be opened.
    NoOutput(String),
    /// The file could not be decoded.
    Decode { path: PathBuf, message: String },
    /// kira refused to start the sound.
    Play(String),
    /// The effect chain failed.
    Effects(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoOutput(m) => write!(f, "нет аудиовыхода: {m}"),
            Self::Decode { path, message } => {
                write!(f, "не удалось декодировать {}: {message}", path.display())
            }
            Self::Play(m) => write!(f, "не удалось запустить воспроизведение: {m}"),
            Self::Effects(m) => write!(f, "ошибка эффектов: {m}"),
        }
    }
}

impl std::error::Error for AudioError {}
