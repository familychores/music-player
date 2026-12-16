//! Online search.
//!
//! * YouTube Music and SoundCloud are searched by calling the external
//!   `yt-dlp` binary (`std::process::Command`) with a 10 second timeout.
//! * Spotify and Yandex Music are honest stubs: without keys they report
//!   "требуется API-ключ / OAuth-токен", with keys they report that the
//!   integration is not implemented. They never panic.
//!
//! Every function here is blocking; call them from worker threads.

use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Search timeout (requirement: 10 seconds).
pub const SEARCH_TIMEOUT: Duration = Duration::from_secs(10);
/// Audio download timeout (downloads are much slower than search).
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(240);
/// Seconds without progress are reported as a timeout.
const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Default number of results requested per provider.
pub const DEFAULT_LIMIT: usize = 8;

/// Search sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    YouTubeMusic,
    SoundCloud,
    Spotify,
    YandexMusic,
}

impl Source {
    pub const ALL: [Source; 4] = [
        Source::YouTubeMusic,
        Source::SoundCloud,
        Source::Spotify,
        Source::YandexMusic,
    ];

    /// Full provider name.
    pub fn label(self) -> &'static str {
        match self {
            Self::YouTubeMusic => "YouTube Music",
            Self::SoundCloud => "SoundCloud",
            Self::Spotify => "Spotify",
            Self::YandexMusic => "Яндекс Музыка",
        }
    }

    /// Short badge text.
    pub fn short(self) -> &'static str {
        match self {
            Self::YouTubeMusic => "YT Music",
            Self::SoundCloud => "SoundCloud",
            Self::Spotify => "Spotify",
            Self::YandexMusic => "Яндекс",
        }
    }

    /// Spotify and Yandex Music are stubs (no public key-less API).
    pub fn is_stub(self) -> bool {
        matches!(self, Self::Spotify | Self::YandexMusic)
    }

    /// Badge color.
    pub fn badge_rgb(self) -> [u8; 3] {
        match self {
            Self::YouTubeMusic => [0xE5, 0x21, 0x2B],
            Self::SoundCloud => [0xF5, 0x50, 0x00],
            Self::Spotify => [0x1D, 0xB9, 0x54],
            Self::YandexMusic => [0xE8, 0xB4, 0x00],
        }
    }

    /// Human readable explanation shown next to stub providers.
    pub fn stub_note(self) -> &'static str {
        match self {
            Self::Spotify => "заглушка: требуется API-ключ / OAuth-токен",
            Self::YandexMusic => "заглушка: требуется API-ключ / OAuth-токен",
            _ => "",
        }
    }
}

/// One search result.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchResult {
    pub source: Source,
    pub title: String,
    pub uploader: String,
    /// Duration in seconds, when known.
    pub duration_secs: Option<f64>,
    /// Page URL (opened by yt-dlp when downloading).
    pub url: String,
    /// Cover image URL, when the provider exposes one.
    pub thumbnail_url: Option<String>,
}

/// API keys / tokens entered in the settings (used by the stub providers).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credentials {
    pub spotify_client_id: String,
    pub spotify_client_secret: String,
    pub spotify_access_token: String,
    pub yandex_token: String,
    pub yandex_client_id: String,
}

impl Credentials {
    /// Spotify can be called with a client-credentials pair or a ready OAuth token.
    pub fn spotify_ready(&self) -> bool {
        !self.spotify_access_token.trim().is_empty()
            || (!self.spotify_client_id.trim().is_empty() && !self.spotify_client_secret.trim().is_empty())
    }

    /// Yandex Music requires an OAuth token.
    pub fn yandex_ready(&self) -> bool {
        !self.yandex_token.trim().is_empty()
    }
}

/// User-facing search errors (Russian).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchError {
    /// yt-dlp is not installed / not in PATH.
    YtDlpMissing,
    /// The process did not finish in time.
    Timeout,
    /// yt-dlp failed or produced no usable output.
    Failed(String),
    /// The provider needs API keys that were not configured.
    CredentialsRequired { provider: &'static str, detail: &'static str },
    /// The provider is a stub: keys are present but integration is not implemented.
    NotImplemented { provider: &'static str },
}

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::YtDlpMissing => f.write_str("yt-dlp не найден в PATH — онлайн-поиск отключён, локальное воспроизведение работает"),
            Self::Timeout => write!(f, "источник не ответил за {} с", SEARCH_TIMEOUT.as_secs()),
            Self::Failed(m) => write!(f, "yt-dlp: {m}"),
            Self::CredentialsRequired { provider, detail } => {
                write!(f, "{provider}: требуется API-ключ / OAuth-токен ({detail})")
            }
            Self::NotImplemented { provider } => write!(
                f,
                "{provider}: ключи заданы, но интеграция не реализована (честная заглушка)"
            ),
        }
    }
}

impl std::error::Error for SearchError {}

/// Searches `PATH` for an executable named `yt-dlp`.
pub fn find_ytdlp() -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join("yt-dlp");
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file() && meta.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

/// Searches all providers with the same query; dispatches to yt-dlp for the
/// real providers and produces the honest stub errors for Spotify/Яндекс.
pub fn search(
    ytdlp: Option<&YtDlp>,
    source: Source,
    query: &str,
    creds: &Credentials,
) -> Result<Vec<SearchResult>, SearchError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(SearchError::Failed("пустой поисковый запрос".to_string()));
    }
    match source {
        Source::Spotify => {
            if creds.spotify_ready() {
                Err(SearchError::NotImplemented { provider: "Spotify" })
            } else {
                Err(SearchError::CredentialsRequired {
                    provider: "Spotify",
                    detail: "укажите Client ID + Client Secret или OAuth-токен в настройках",
                })
            }
        }
        Source::YandexMusic => {
            if creds.yandex_ready() {
                Err(SearchError::NotImplemented { provider: "Яндекс Музыка" })
            } else {
                Err(SearchError::CredentialsRequired {
                    provider: "Яндекс Музыка",
                    detail: "укажите OAuth-токен в настройках",
                })
            }
        }
        Source::YouTubeMusic | Source::SoundCloud => {
            let ytdlp = ytdlp.ok_or(SearchError::YtDlpMissing)?;
            ytdlp.search(source, query, DEFAULT_LIMIT)
        }
    }
}

/// Handle to the external `yt-dlp` binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtDlp {
    path: PathBuf,
}

impl YtDlp {
    /// Looks up `yt-dlp` in `PATH`.
    pub fn discover() -> Option<Self> {
        find_ytdlp().map(|path| Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Searches YouTube Music (`ytsearch`) or SoundCloud (`scsearch`).
    /// Blocks for at most [`SEARCH_TIMEOUT`].
    pub fn search(&self, source: Source, query: &str, limit: usize) -> Result<Vec<SearchResult>, SearchError> {
        let query = query.trim();
        if query.is_empty() {
            return Err(SearchError::Failed("пустой поисковый запрос".to_string()));
        }
        let target = match source {
            Source::YouTubeMusic => format!("ytsearch{}:{}", limit.max(1), query),
            Source::SoundCloud => format!("scsearch{}:{}", limit.max(1), query),
            _ => return Err(SearchError::Failed("источник не поддерживает yt-dlp".to_string())),
        };
        let mut cmd = Command::new(&self.path);
        cmd.arg("--flat-playlist")
            .arg("--no-warnings")
            .arg("--ignore-errors")
            .arg("--no-progress")
            .arg("--print")
            .arg("%(id)s\t%(title)s\t%(duration)s\t%(uploader)s\t%(url)s\t%(webpage_url)s\t%(thumbnail)s")
            .arg(&target);
        let out = run_with_timeout(&mut cmd, SEARCH_TIMEOUT)?;
        if out.timed_out {
            return Err(SearchError::Timeout);
        }
        let results = parse_print_output(source, &out.stdout);
        if results.is_empty() {
            let msg = last_non_empty_line(&out.stderr).unwrap_or_else(|| "ничего не найдено".to_string());
            return Err(SearchError::Failed(msg));
        }
        Ok(results)
    }

    /// Downloads the best audio of `url` and returns a local audio file.
    ///
    /// Uses `yt-dlp -x --audio-format mp3`, so `ffmpeg` must be installed for
    /// sources that do not offer an mp3 stream directly.
    pub fn download_audio(&self, url: &str, out_dir: &Path) -> Result<PathBuf, SearchError> {
        if url.trim().is_empty() {
            return Err(SearchError::Failed("пустая ссылка".to_string()));
        }
        std::fs::create_dir_all(out_dir).map_err(|e| SearchError::Failed(format!("каталог {}: {e}", out_dir.display())))?;
        let template = out_dir.join("%(id)s.%(ext)s");
        let mut cmd = Command::new(&self.path);
        cmd.arg("--no-playlist")
            .arg("--no-warnings")
            .arg("--no-progress")
            .arg("-f")
            .arg("bestaudio/best")
            .arg("-x")
            .arg("--audio-format")
            .arg("mp3")
            .arg("--audio-quality")
            .arg("0")
            .arg("-o")
            .arg(&template)
            .arg("--print")
            .arg("after_move:filepath")
            .arg(url);
        let out = run_with_timeout(&mut cmd, DOWNLOAD_TIMEOUT)?;
        if out.timed_out {
            return Err(SearchError::Timeout);
        }
        let path = out
            .stdout
            .lines()
            .rev()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(PathBuf::from);
        if out.status_success {
            if let Some(path) = path.filter(|p| p.is_file()) {
                return Ok(path);
            }
        }
        let msg = last_non_empty_line(&out.stderr).unwrap_or_else(|| "не удалось скачать аудио (нужен ffmpeg?)".to_string());
        Err(SearchError::Failed(msg))
    }
}

/// Parses `yt-dlp --print` output (one tab-separated record per line).
fn parse_print_output(source: Source, stdout: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 5 {
            continue;
        }
        let field = |i: usize| -> Option<&str> {
            cols.get(i).map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "NA")
        };
        let id = field(0).unwrap_or("");
        let Some(title) = field(1) else { continue };
        let duration = field(2).and_then(|d| d.parse::<f64>().ok()).filter(|d| *d > 0.0);
        let uploader = field(3).unwrap_or("").to_string();
        let mut url = field(5).or_else(|| field(4)).unwrap_or("").to_string();
        if !url.starts_with("http") && source == Source::YouTubeMusic && !id.is_empty() {
            url = format!("https://www.youtube.com/watch?v={id}");
        }
        if !url.starts_with("http") {
            continue;
        }
        let mut thumbnail = field(6).filter(|t| t.starts_with("http")).map(str::to_string);
        if thumbnail.is_none() && source == Source::YouTubeMusic && !id.is_empty() {
            thumbnail = Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));
        }
        results.push(SearchResult {
            source,
            title: title.to_string(),
            uploader,
            duration_secs: duration,
            url,
            thumbnail_url: thumbnail,
        });
    }
    results
}

fn last_non_empty_line(text: &str) -> Option<String> {
    text.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_string)
}

struct TimedOutput {
    timed_out: bool,
    status_success: bool,
    stdout: String,
    stderr: String,
}

/// Runs a command with piped stdout/stderr and a hard timeout.
fn run_with_timeout(cmd: &mut Command, timeout: Duration) -> Result<TimedOutput, SearchError> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| SearchError::Failed(format!("не удалось запустить процесс: {e}")))?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let mut status_success = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                status_success = status.success();
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let stdout = stdout_reader.join().unwrap_or_default();
    let stderr = stderr_reader.join().unwrap_or_default();
    Ok(TimedOutput {
        timed_out,
        status_success,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_print_output() {
        let out = "abc123\tSong One\t213\tArtist A\thttps://www.youtube.com/watch?v=abc123\tNA\tNA\n\
                   xyz\tSong Two\tNA\tArtist B\tNA\thttps://soundcloud.com/b/two\tNA\n\
                   bad line without tabs\n\
                   def\tSong Three\t100\tArtist C\thttps://www.youtube.com/watch?v=def\tNA\thttps://img/x.jpg\n";
        let yt = parse_print_output(Source::YouTubeMusic, out);
        assert_eq!(yt.len(), 3);
        assert_eq!(yt[0].url, "https://www.youtube.com/watch?v=abc123");
        assert_eq!(yt[0].duration_secs, Some(213.0));
        assert_eq!(yt[0].thumbnail_url.as_deref(), Some("https://i.ytimg.com/vi/abc123/mqdefault.jpg"));
        assert_eq!(yt[2].thumbnail_url.as_deref(), Some("https://img/x.jpg"));
        let sc = parse_print_output(Source::SoundCloud, out);
        assert_eq!(sc[1].url, "https://soundcloud.com/b/two");
        assert_eq!(sc[1].duration_secs, None);
    }

    #[test]
    fn stubs_are_honest() {
        let creds = Credentials::default();
        let err = search(None, Source::Spotify, "query", &creds).unwrap_err();
        assert!(matches!(err, SearchError::CredentialsRequired { provider: "Spotify", .. }));
        assert!(err.to_string().contains("требуется API-ключ / OAuth-токен"));

        let err = search(None, Source::YandexMusic, "query", &creds).unwrap_err();
        assert!(matches!(err, SearchError::CredentialsRequired { provider: "Яндекс Музыка", .. }));

        let creds = Credentials {
            spotify_access_token: "token".into(),
            yandex_token: "token".into(),
            ..Credentials::default()
        };
        assert!(matches!(
            search(None, Source::Spotify, "query", &creds).unwrap_err(),
            SearchError::NotImplemented { provider: "Spotify" }
        ));
        assert!(matches!(
            search(None, Source::YandexMusic, "query", &creds).unwrap_err(),
            SearchError::NotImplemented { provider: "Яндекс Музыка" }
        ));
    }

    #[test]
    fn missing_ytdlp_is_reported() {
        let creds = Credentials::default();
        let err = search(None, Source::YouTubeMusic, "query", &creds).unwrap_err();
        assert_eq!(err, SearchError::YtDlpMissing);
        assert!(err.to_string().contains("yt-dlp не найден"));
        let err = search(None, Source::SoundCloud, "   ", &creds).unwrap_err();
        assert!(matches!(err, SearchError::Failed(_)));
    }

    #[test]
    fn timeout_kills_process() {
        let mut cmd = Command::new("sleep");
        cmd.arg("5");
        let started = Instant::now();
        let out = run_with_timeout(&mut cmd, Duration::from_millis(150)).unwrap();
        assert!(out.timed_out);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn captures_stdout_and_status() {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg("printf 'hello\\n'; printf 'oops' 1>&2; exit 3");
        let out = run_with_timeout(&mut cmd, Duration::from_secs(5)).unwrap();
        assert!(!out.timed_out);
        assert!(!out.status_success);
        assert_eq!(out.stdout.trim(), "hello");
        assert_eq!(out.stderr, "oops");
    }
}
