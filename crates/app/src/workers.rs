//! Background workers: everything blocking (network, download, BPM analysis)
//! runs in threads and reports back through `mpsc` channels.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use mp_lyrics::{LrclibClient, RemoteLyrics, TrackQuery};

/// Message sent by the LRCLIB worker.
pub struct LyricsMsg {
    /// The track the lyrics were requested for (stale answers are ignored).
    pub path: PathBuf,
    pub result: Result<Option<RemoteLyrics>, String>,
}

/// Spawns a thread that queries LRCLIB for `query`.
pub fn spawn_lyrics_fetch(tx: Sender<LyricsMsg>, path: PathBuf, query: TrackQuery) {
    std::thread::spawn(move || {
        let result = LrclibClient::new()
            .and_then(|client| client.fetch(&query))
            .map_err(|e| e.to_string());
        let _ = tx.send(LyricsMsg { path, result });
    });
}

/// Message sent by the BPM analysis worker.
pub struct BpmMsg {
    /// Track the tempo belongs to (stale answers are ignored).
    pub path: PathBuf,
    pub bpm: Option<f32>,
}

/// Spawns a thread that estimates the tempo of `path`.
pub fn spawn_bpm_estimate(tx: Sender<BpmMsg>, path: PathBuf) {
    std::thread::spawn(move || {
        let bpm = mp_audio::estimate_bpm(&path);
        let _ = tx.send(BpmMsg { path, bpm });
    });
}
