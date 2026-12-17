//! Background workers: decoding audio, rendering effects and preparing
//! tracks all happen in threads and report back through `mpsc` channels, so
//! the UI thread never blocks on playback start or effect changes.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use mp_audio::{prepare_file, Effects, PreparedTrack};

/// Message sent by the track preparation worker.
pub struct PrepareMsg {
    /// Monotonic request id (stale answers are ignored).
    pub generation: u64,
    /// Result of decoding + effect rendering.
    pub result: Result<PreparedTrack, String>,
}

/// Spawns a thread that decodes `path` and renders `effects` into it.
/// Decoding and offline effect rendering can take seconds on long tracks, so
/// this must never run on the UI thread.
pub fn spawn_prepare(
    tx: Sender<PrepareMsg>,
    generation: u64,
    path: PathBuf,
    effects: Effects,
) {
    std::thread::spawn(move || {
        let result = prepare_file(&path, &effects).map_err(|e| e.to_string());
        let _ = tx.send(PrepareMsg { generation, result });
    });
}
