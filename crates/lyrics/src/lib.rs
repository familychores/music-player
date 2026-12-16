//! Lyrics: own LRC parser, LRCLIB client (reqwest + rustls) and synchronisation.
//!
//! ```no_run
//! use mp_lyrics::{parse_lrc, LrclibClient, TrackQuery};
//!
//! let lyrics = parse_lrc("[00:01.00]Hello\n[00:03.00]World\n");
//! assert_eq!(lyrics.line_at(2.0), Some(0));
//!
//! let client = LrclibClient::new().unwrap();
//! let query = TrackQuery {
//!     title: "Song".into(),
//!     artist: "Artist".into(),
//!     album: None,
//!     duration_secs: Some(180.0),
//! };
//! let remote = client.fetch(&query).unwrap();
//! ```

pub mod json;
mod lrc;
mod lrclib;

pub use lrc::{parse_lrc, Line, Lyrics, Word};
pub use lrclib::{LrclibClient, RemoteLyrics, TrackQuery, USER_AGENT};

use std::fmt;

/// Errors of the lyrics crate (user-facing messages are built by the app).
#[derive(Debug)]
pub enum LyricsError {
    /// Network / timeout / TLS problem.
    Network(String),
    /// LRCLIB answered with an unexpected HTTP status.
    Http(u16),
    /// The response body was not valid JSON.
    Json(String),
}

impl fmt::Display for LyricsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(m) => write!(f, "сеть недоступна: {m}"),
            Self::Http(code) => write!(f, "LRCLIB ответил HTTP {code}"),
            Self::Json(m) => write!(f, "некорректный ответ LRCLIB: {m}"),
        }
    }
}

impl std::error::Error for LyricsError {}
