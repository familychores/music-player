//! Background downloads of tracks from links.
//!
//! When `yt-dlp` is installed it extracts the best audio from YouTube, VK,
//! SoundCloud and thousands of other sites (and converts it to mp3 when
//! `ffmpeg` is present). If `yt-dlp` is missing, the worker automatically
//! downloads the official single-file build into the per-user data directory
//! (`~/.local/share/music-player/bin` on Linux,
//! `%LOCALAPPDATA%\music-player\bin` on Windows), so site links work out of
//! the box. Direct http(s) links to supported audio files are fetched with
//! `curl` or `wget` even without `yt-dlp`. Everything runs in a worker thread
//! and reports back through an `mpsc` channel, so the UI never blocks.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use directories::{BaseDirs, UserDirs};

/// Message sent by the download worker.
pub struct DownloadMsg {
    /// Downloaded local file path or a user-facing error.
    pub result: Result<PathBuf, String>,
}

/// Directory where downloaded tracks are saved (`<Music>/Music Player`, with
/// fallbacks to Downloads / `$HOME/Music` / current directory).
pub fn default_download_dir() -> PathBuf {
    if let Some(user) = UserDirs::new() {
        if let Some(audio) = user.audio_dir() {
            return audio.join("Music Player");
        }
        if let Some(downloads) = user.download_dir() {
            return downloads.join("Music Player");
        }
        return user.home_dir().join("Music").join("Music Player");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Music")
        .join("Music Player")
}

/// Hides the console window that Windows would otherwise flash for every
/// short-lived helper process (`curl`, `yt-dlp`, `ffmpeg`, ...).
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

/// File name of the official `yt-dlp` executable on this platform.
fn ytdlp_exe_name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

/// Returns whether a tool is runnable by probing it with `args`.
fn tool_available(program: &str, args: &[&str]) -> bool {
    let mut command = Command::new(program);
    command.args(args);
    hide_console(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Returns whether the executable at `program` answers `--version`.
fn ytdlp_works(program: &Path) -> bool {
    let mut command = Command::new(program);
    command.arg("--version");
    hide_console(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

/// Candidate locations of `yt-dlp`: `PATH`, the app's own data directory
/// (auto-provisioned), `~/.local/bin` (install.sh) and common system paths
/// (for desktops that launch apps with a minimal `PATH`).
fn ytdlp_candidates() -> Vec<PathBuf> {
    let exe = ytdlp_exe_name();
    let mut candidates = vec![PathBuf::from(exe)];
    if let Some(dirs) = BaseDirs::new() {
        candidates.push(dirs.data_local_dir().join("music-player/bin").join(exe));
        candidates.push(dirs.data_dir().join("music-player/bin").join(exe));
        #[cfg(not(windows))]
        candidates.push(dirs.home_dir().join(".local/bin").join(exe));
    } else if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        #[cfg(not(windows))]
        candidates.push(home.join(".local/bin").join(exe));
        candidates.push(home.join(".local/share/music-player/bin").join(exe));
    }
    #[cfg(not(windows))]
    {
        candidates.push(PathBuf::from("/usr/local/bin/yt-dlp"));
        candidates.push(PathBuf::from("/usr/bin/yt-dlp"));
    }
    candidates
}

/// Finds a runnable `yt-dlp`, or `None` if it still has to be downloaded.
fn find_ytdlp() -> Option<PathBuf> {
    ytdlp_candidates()
        .into_iter()
        .find(|candidate| ytdlp_works(candidate))
}

/// Whether `yt-dlp` is installed or already auto-provisioned.
pub fn has_ytdlp() -> bool {
    find_ytdlp().is_some()
}

/// Directory where the app stores its auto-downloaded `yt-dlp`.
fn ytdlp_bin_dir() -> Option<PathBuf> {
    BaseDirs::new()
        .map(|dirs| dirs.data_local_dir().join("music-player").join("bin"))
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".local/share/music-player/bin"))
        })
}

/// Human-readable explanation of where the app will download `yt-dlp` and
/// what it needs for that (shown in the download window before provisioning).
pub fn ytdlp_provision_hint() -> String {
    let location = ytdlp_bin_dir()
        .map(|dir| dir.join(ytdlp_exe_name()).display().to_string())
        .unwrap_or_else(|| "папку данных music-player/bin".to_string());
    let requirement = if cfg!(windows) {
        "в Windows 10/11 уже есть curl.exe"
    } else {
        "нужны curl или wget и python3"
    };
    format!(
        "yt-dlp ещё не установлен — при первой загрузке по ссылке плеер сам скачает его в {location} ({requirement})."
    )
}

/// Manual recovery hint when automatic provisioning fails.
fn manual_install_hint() -> &'static str {
    if cfg!(windows) {
        "Проверьте интернет и наличие curl.exe (в Windows 10/11 он встроен) и повторите."
    } else {
        "Установите его вручную: sudo apt install yt-dlp или sudo pacman -S yt-dlp, либо запустите ./install.sh."
    }
}

/// Downloads `url` into `dest` with `curl` or `wget` (blocking).
fn fetch_to(url: &str, dest: &Path) -> Result<(), String> {
    let mut command = if tool_available("curl", &["--version"]) {
        let mut cmd = Command::new("curl");
        cmd.args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "-o"])
            .arg(dest)
            .arg("--")
            .arg(url);
        cmd
    } else if tool_available("wget", &["--version"]) {
        let mut cmd = Command::new("wget");
        cmd.args(["-q", "-O"]).arg(dest).arg("--").arg(url);
        cmd
    } else {
        return Err(if cfg!(windows) {
            "нужен curl.exe (в Windows 10/11 он встроен)".to_string()
        } else {
            "нужен curl или wget".to_string()
        });
    };
    hide_console(&mut command);
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("не удалось запустить загрузчик: {e}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(dest);
        let details = last_error_lines(&output);
        return Err(if details.is_empty() {
            format!("загрузчик завершился с ошибкой ({})", output.status)
        } else {
            details
        });
    }
    Ok(())
}

/// Downloads the official single-file `yt-dlp` build into the app data dir.
fn provision_ytdlp() -> Result<PathBuf, String> {
    let dir = ytdlp_bin_dir()
        .ok_or_else(|| "не удалось определить каталог данных пользователя".to_string())?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("не удалось создать {}: {e}", dir.display()))?;
    let exe = ytdlp_exe_name();
    let target = dir.join(exe);
    let part = dir.join(format!("{exe}.part"));
    let url = if cfg!(windows) {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    } else {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"
    };
    let _ = std::fs::remove_file(&part);
    fetch_to(url, &part)?;
    let size = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if size < 1024 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("скачанный файл {exe} слишком маленький"));
    }
    #[cfg(unix)]
    {
        let mut permissions = std::fs::metadata(&part)
            .map_err(|e| format!("не удалось прочитать права {exe}: {e}"))?
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&part, permissions)
            .map_err(|e| format!("не удалось сделать {exe} исполняемым: {e}"))?;
    }
    std::fs::rename(&part, &target).map_err(|e| format!("не удалось сохранить {exe}: {e}"))?;
    if !ytdlp_works(&target) {
        let _ = std::fs::remove_file(&target);
        #[cfg(not(windows))]
        if !tool_available("python3", &["--version"]) {
            return Err("yt-dlp скачан, но не запускается: не найден python3".to_string());
        }
        return Err(format!("скачанный {exe} не запускается"));
    }
    Ok(target)
}

/// Whether `ffmpeg` is installed (lets yt-dlp convert audio to mp3).
pub fn has_ffmpeg() -> bool {
    tool_available("ffmpeg", &["-version"])
}

/// Checks that a link is a plain http(s) URL without whitespace/control chars.
pub fn validate_url(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Вставьте ссылку на трек".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("Ссылка должна начинаться с http:// или https://".to_string());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("В ссылке не должно быть пробелов и переводов строк".to_string());
    }
    Ok(trimmed.to_string())
}

/// Decodes `%XX` escapes in a URL path segment.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(byte) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// File name derived from the last path segment of a URL (without query).
pub fn filename_from_url(url: &str) -> Option<String> {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let segment = without_query.rsplit('/').next()?.trim();
    if segment.is_empty() {
        return None;
    }
    let decoded = percent_decode(segment);
    let cleaned: String = decoded
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Appends ` (2)`, ` (3)`, … before the extension until the path is free.
fn unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "track".to_string());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    for n in 2..10_000u32 {
        let name = if ext.is_empty() {
            format!("{stem} ({n})")
        } else {
            format!("{stem} ({n}).{ext}")
        };
        let candidate = path.with_file_name(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path
}

fn last_error_lines(output: &std::process::Output) -> String {
    let text = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("WARNING"))
        .collect();
    let picked = lines
        .iter()
        .rev()
        .take(3)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("; ");
    if picked.is_empty() {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .join("; ")
    } else {
        picked
    }
}

fn download_with_ytdlp(program: &Path, url: &str, dest_dir: &Path) -> Result<PathBuf, String> {
    let mut cmd = Command::new(program);
    cmd.arg("--no-playlist")
        .arg("--no-simulate")
        .arg("--no-progress")
        .arg("--no-warnings")
        .arg("--newline")
        .arg("--print")
        .arg("after_move:filepath")
        .arg("-P")
        .arg(dest_dir)
        .arg("-o")
        .arg("%(title).120s [%(id)s].%(ext)s");
    if has_ffmpeg() {
        cmd.args([
            "--extract-audio",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
        ]);
    } else {
        // No ffmpeg: keep the original audio container and prefer formats
        // the player can decode directly (m4a/mp4, mp3, ogg, flac, wav).
        cmd.args([
            "-f",
            "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio[ext=ogg]/bestaudio[ext=flac]/bestaudio[ext=wav]/bestaudio/best",
        ]);
    }
    cmd.arg("--").arg(url);
    hide_console(&mut cmd);
    let output = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;
    if !output.status.success() {
        let details = last_error_lines(&output);
        return Err(if details.is_empty() {
            format!("yt-dlp завершился с ошибкой ({})", output.status)
        } else {
            format!("yt-dlp: {details}")
        });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(path) = stdout
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty() && Path::new(line).is_file())
        .map(PathBuf::from)
    {
        return Ok(path);
    }
    Err("yt-dlp не сообщил путь к скачанному файлу".to_string())
}

fn download_direct(url: &str, dest_dir: &Path) -> Result<PathBuf, String> {
    let filename = filename_from_url(url)
        .ok_or_else(|| "Не удалось определить имя файла из ссылки".to_string())?;
    if !mp_audio::is_supported_audio(Path::new(&filename)) {
        return Err("Прямая ссылка должна вести на mp3, ogg, flac, wav, mp4 или m4a.".to_string());
    }
    let final_path = unique_path(dest_dir.join(&filename));
    let file_name = final_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| filename);
    let part_path = dest_dir.join(format!("{file_name}.part"));
    let _ = std::fs::remove_file(&part_path);

    fetch_to(url, &part_path).map_err(|e| format!("Не удалось скачать файл: {e}"))?;
    if !part_path.is_file() || std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0) == 0 {
        let _ = std::fs::remove_file(&part_path);
        return Err("Скачанный файл пуст".to_string());
    }
    std::fs::rename(&part_path, &final_path)
        .map_err(|e| format!("Не удалось сохранить файл: {e}"))?;
    Ok(final_path)
}

/// Whether the URL path ends in a supported audio extension and can bypass
/// `yt-dlp` with a plain HTTP download.
fn is_direct_audio_url(url: &str) -> bool {
    filename_from_url(url).is_some_and(|name| mp_audio::is_supported_audio(Path::new(&name)))
}

/// Downloads a track from `url` into `dest_dir` (blocking; call on a worker).
///
/// * installed `yt-dlp` (PATH, `~/.local/bin`, app data, system dirs) handles
///   any supported site or direct link;
/// * otherwise a direct link to a supported audio file is fetched right away;
/// * otherwise the official `yt-dlp` build is auto-downloaded once and used.
pub fn download_url(url: &str, dest_dir: &Path) -> Result<PathBuf, String> {
    let url = validate_url(url)?;
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Не удалось создать папку {}: {e}", dest_dir.display()))?;
    if let Some(program) = find_ytdlp() {
        return download_with_ytdlp(&program, &url, dest_dir);
    }
    if is_direct_audio_url(&url) {
        return download_direct(&url, dest_dir);
    }
    let program = provision_ytdlp().map_err(|e| {
        format!(
            "Не удалось автоматически скачать yt-dlp ({e}). {}",
            manual_install_hint()
        )
    })?;
    download_with_ytdlp(&program, &url, dest_dir)
}

/// Spawns a worker thread that downloads `url` into `dest_dir`.
pub fn spawn_download(tx: Sender<DownloadMsg>, url: String, dest_dir: PathBuf) {
    std::thread::spawn(move || {
        let result = download_url(&url, &dest_dir);
        let _ = tx.send(DownloadMsg { result });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_http_links() {
        assert_eq!(
            validate_url("  https://example.com/a.mp3  ").unwrap(),
            "https://example.com/a.mp3"
        );
        assert!(validate_url("").is_err());
        assert!(validate_url("ftp://example.com/a.mp3").is_err());
        assert!(validate_url("https://example.com/a b.mp3").is_err());
        assert!(validate_url("https://example.com/\n--help").is_err());
    }

    #[test]
    fn extracts_filename_from_url() {
        assert_eq!(
            filename_from_url("https://example.com/music/My%20Song.mp3?token=1#part").as_deref(),
            Some("My Song.mp3")
        );
        assert_eq!(filename_from_url("https://example.com/").as_deref(), None);
        assert_eq!(
            filename_from_url("https://example.com/a%2Fb.m4a").as_deref(),
            Some("a_b.m4a")
        );
    }

    #[test]
    fn ytdlp_binary_name_matches_platform() {
        if cfg!(windows) {
            assert_eq!(ytdlp_exe_name(), "yt-dlp.exe");
        } else {
            assert_eq!(ytdlp_exe_name(), "yt-dlp");
        }
        assert!(ytdlp_provision_hint().contains(ytdlp_exe_name()));
    }

    #[test]
    fn direct_links_are_detected_by_extension() {
        assert!(is_direct_audio_url("https://example.com/a.mp3?x=1"));
        assert!(is_direct_audio_url("https://example.com/a%20b.m4a#t"));
        assert!(is_direct_audio_url("http://example.com/a.MP4"));
        assert!(!is_direct_audio_url("https://youtube.com/watch?v=abc"));
        assert!(!is_direct_audio_url("https://example.com/page.html"));
    }

    #[test]
    fn unique_names_do_not_overwrite() {
        let dir = std::env::temp_dir().join(format!(
            "mp-download-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("song.mp3");
        std::fs::write(&first, b"x").unwrap();
        let second = unique_path(first.clone());
        assert_eq!(second.file_name().unwrap(), "song (2).mp3");
        let _ = std::fs::remove_dir_all(dir);
    }
}
