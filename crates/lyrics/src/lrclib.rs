//! LRCLIB (https://lrclib.net) client built on reqwest + rustls (no OpenSSL).
//!
//! All functions are blocking and meant to be called from a worker thread;
//! the HTTP client has a 10 second timeout.

use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::StatusCode;

use crate::json::Json;
use crate::LyricsError;

/// User agent sent to LRCLIB (their API asks for a descriptive one).
pub const USER_AGENT: &str = concat!(
    "music-player/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/example/music-player)"
);

/// Lyrics returned by LRCLIB.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteLyrics {
    /// LRC text with timecodes (may contain enhanced word timings).
    pub synced: Option<String>,
    /// Plain unsynchronised text.
    pub plain: Option<String>,
    /// LRCLIB marks instrumental tracks (no lyrics on purpose).
    pub instrumental: bool,
}

impl RemoteLyrics {
    /// Extracts lyrics fields from one LRCLIB JSON object.
    pub fn from_json(value: &Json) -> Self {
        let non_empty = |key: &str| -> Option<String> {
            value
                .get(key)
                .and_then(Json::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        Self {
            synced: non_empty("syncedLyrics"),
            plain: non_empty("plainLyrics"),
            instrumental: value.get("instrumental").and_then(Json::as_bool).unwrap_or(false),
        }
    }

    /// True when there is nothing to show.
    pub fn is_empty(&self) -> bool {
        self.synced.is_none() && self.plain.is_none()
    }
}

/// What to look for.
#[derive(Clone, Debug)]
pub struct TrackQuery {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// Duration in seconds; LRCLIB matches exact durations, so this improves accuracy.
    pub duration_secs: Option<f64>,
}

/// Blocking LRCLIB client.
pub struct LrclibClient {
    http: Client,
    base_url: String,
}

impl LrclibClient {
    /// Creates a client for the official LRCLIB server with a 10 s timeout.
    pub fn new() -> Result<Self, LyricsError> {
        Self::with_base_url("https://lrclib.net")
    }

    /// Creates a client for another server (tests, mirrors).
    pub fn with_base_url(base_url: &str) -> Result<Self, LyricsError> {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(USER_AGENT)
            .build()
            .map_err(|e| LyricsError::Network(e.to_string()))?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
        })
    }

    /// Looks up lyrics: exact `/api/get` match first, then `/api/search`.
    /// Returns `Ok(None)` when nothing was found.
    pub fn fetch(&self, query: &TrackQuery) -> Result<Option<RemoteLyrics>, LyricsError> {
        if let Some(duration) = query.duration_secs.filter(|d| d.is_finite() && *d > 0.0) {
            let mut params: Vec<(&str, String)> = vec![
                ("artist_name", query.artist.clone()),
                ("track_name", query.title.clone()),
                ("duration", format!("{}", duration.round() as i64)),
            ];
            if let Some(album) = query.album.as_ref().filter(|a| !a.trim().is_empty()) {
                params.push(("album_name", album.clone()));
            }
            let url = format!("{}/api/get", self.base_url);
            match self.get_json(&url, &params)? {
                GetResult::Found(json) => {
                    let lyrics = RemoteLyrics::from_json(&json);
                    if !lyrics.is_empty() || lyrics.instrumental {
                        return Ok(Some(lyrics));
                    }
                }
                GetResult::NotFound => {}
            }
        }
        self.search(query)
    }

    fn search(&self, query: &TrackQuery) -> Result<Option<RemoteLyrics>, LyricsError> {
        let mut params: Vec<(&str, String)> = vec![("track_name", query.title.clone())];
        if !query.artist.trim().is_empty() {
            params.push(("artist_name", query.artist.clone()));
        }
        let url = format!("{}/api/search", self.base_url);
        let Some(json) = self.get_json(&url, &params)?.into_found() else {
            return Ok(None);
        };
        let Some(items) = json.as_array() else {
            return Ok(None);
        };
        let all: Vec<RemoteLyrics> = items.iter().map(RemoteLyrics::from_json).collect();
        if let Some(best) = all.iter().find(|l| l.synced.is_some()) {
            return Ok(Some(best.clone()));
        }
        if let Some(plain) = all.into_iter().find(|l| l.plain.is_some()) {
            return Ok(Some(plain));
        }
        Ok(None)
    }

    fn get_json(&self, url: &str, params: &[(&str, String)]) -> Result<GetResult, LyricsError> {
        let response = self
            .http
            .get(url)
            .query(params)
            .send()
            .map_err(|e| LyricsError::Network(e.to_string()))?;
        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(GetResult::NotFound);
        }
        if !status.is_success() {
            return Err(LyricsError::Http(status.as_u16()));
        }
        let body = response.text().map_err(|e| LyricsError::Network(e.to_string()))?;
        let json = Json::parse(&body).map_err(LyricsError::Json)?;
        Ok(GetResult::Found(json))
    }
}

enum GetResult {
    Found(Json),
    NotFound,
}

impl GetResult {
    fn into_found(self) -> Option<Json> {
        match self {
            Self::Found(json) => Some(json),
            Self::NotFound => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_lyrics_from_json() {
        let v = Json::parse(r#"{"syncedLyrics":"  ","plainLyrics":"hello","instrumental":false}"#).unwrap();
        let r = RemoteLyrics::from_json(&v);
        assert_eq!(r.synced, None);
        assert_eq!(r.plain.as_deref(), Some("hello"));
        assert!(!r.is_empty());
    }

    #[test]
    fn client_builds() {
        assert!(LrclibClient::new().is_ok());
        assert!(LrclibClient::with_base_url("http://127.0.0.1:9/").is_ok());
    }
}
