//! Background workers: everything blocking (network, download, BPM analysis)
//! runs in threads and reports back through `mpsc` channels.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use mp_lyrics::{LrclibClient, RemoteLyrics, TrackQuery};
use mp_search::{Credentials, SearchResult, Source, YtDlp};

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

/// Message sent by the online search worker.
pub struct SearchMsg {
    /// Search generation (stale answers are ignored).
    pub generation: u64,
    pub result: Result<Vec<SearchResult>, String>,
}

/// Spawns a thread that searches `source` via yt-dlp or returns the honest
/// stub error for Spotify / Яндекс Музыка.
pub fn spawn_search(
    tx: Sender<SearchMsg>,
    generation: u64,
    ytdlp: Option<YtDlp>,
    source: Source,
    query: String,
    credentials: Credentials,
) {
    std::thread::spawn(move || {
        let result = mp_search::search(ytdlp.as_ref(), source, &query, &credentials)
            .map_err(|e| e.to_string());
        let _ = tx.send(SearchMsg { generation, result });
    });
}

/// Message sent by the download worker.
pub struct DownloadMsg {
    /// URL that was being downloaded (stale answers are ignored).
    pub url: String,
    pub result: Result<PathBuf, String>,
}

/// Spawns a thread that downloads `url` via yt-dlp into `out_dir`.
pub fn spawn_download(tx: Sender<DownloadMsg>, ytdlp: YtDlp, url: String, out_dir: PathBuf) {
    std::thread::spawn(move || {
        let result = ytdlp.download_audio(&url, &out_dir).map_err(|e| e.to_string());
        let _ = tx.send(DownloadMsg { url, result });
    });
}
