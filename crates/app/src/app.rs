//! Application state, layout and orchestration of the egui app.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::CreationContext;
use egui::{Align, Align2, Context, Frame, Id, Layout, Margin, RichText, Stroke};
use mp_audio::{Effects, Player, Queue, TrackInfo};
use mp_cat::CatAnimator;
use mp_overlay::{LyricView, OverlayAction, OverlayConfig, OverlayModel, OverlayShared};
use mp_search::{Credentials, SearchResult, Source, YtDlp};
use mp_lyrics::{parse_lrc, Lyrics, RemoteLyrics, TrackQuery};
use mp_theme::{Background, BuiltinTheme, Theme};

use crate::background::BackgroundRenderer;
use crate::browser::{BrowserAction, FileBrowser};
use crate::settings::{self, Settings};
use crate::theme_ext::{self, c32, c32a};
use crate::ui;
use crate::workers::{self, BpmMsg, DownloadMsg, LyricsMsg, SearchMsg};

/// Tabs of the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Player,
    Queue,
    Lyrics,
    Effects,
    Themes,
    Cat,
    Search,
    Settings,
}

impl Tab {
    pub(crate) const ALL: [Tab; 8] = [
        Tab::Player,
        Tab::Queue,
        Tab::Lyrics,
        Tab::Effects,
        Tab::Themes,
        Tab::Cat,
        Tab::Search,
        Tab::Settings,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Player => "Плеер",
            Self::Queue => "Очередь",
            Self::Lyrics => "Текст",
            Self::Effects => "Эффекты",
            Self::Themes => "Темы",
            Self::Cat => "Кот",
            Self::Search => "Поиск",
            Self::Settings => "Настройки",
        }
    }
}

/// State of the "Поиск" tab (online search and download).
pub(crate) struct SearchState {
    pub(crate) ytdlp_available: bool,
    pub(crate) source: Source,
    pub(crate) query: String,
    pub(crate) results: Vec<SearchResult>,
    pub(crate) loading: bool,
    pub(crate) downloading: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) credentials: Credentials,
    ytdlp: Option<YtDlp>,
    generation: u64,
}

/// Track metadata shown in the UI (from file name, search result or LRC tags).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackMeta {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
}

impl TrackMeta {
    /// Derives metadata from the file name (`Artist - Title.ext`).
    pub fn from_path(path: &Path) -> Self {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cleaned = stem.replace('_', " ");
        let cleaned = cleaned.trim();
        if let Some((artist, title)) = cleaned.split_once(" - ") {
            let artist = artist.trim();
            let title = title.trim();
            if !artist.is_empty() && !title.is_empty() {
                return Self {
                    title: title.to_string(),
                    artist: artist.to_string(),
                    album: None,
                };
            }
        }
        Self {
            title: cleaned.to_string(),
            artist: String::new(),
            album: None,
        }
    }
}

/// Lyrics currently shown in the lyrics tab.
pub(crate) enum LyricsKind {
    Synced(Lyrics),
    Plain(Vec<String>),
}

#[derive(Default)]
pub(crate) struct LyricsState {
    pub(crate) path: Option<PathBuf>,
    pub(crate) kind: Option<LyricsKind>,
    pub(crate) loading: bool,
    pub(crate) status: Option<String>,
    pub(crate) source: Option<String>,
}

impl LyricsState {
    fn reset(&mut self, path: Option<PathBuf>) {
        self.path = path;
        self.kind = None;
        self.loading = false;
        self.status = None;
        self.source = None;
    }
}

/// Toast message shown at the bottom right.
pub(crate) struct Notice {
    pub(crate) text: String,
    pub(crate) error: bool,
    pub(crate) at: Instant,
}

/// The whole application state.
pub struct MusicPlayerApp {
    pub(crate) player: Player,
    pub(crate) queue: Queue,
    pub(crate) metas: HashMap<PathBuf, TrackMeta>,
    pub(crate) meta: TrackMeta,
    pub(crate) track_info: Option<TrackInfo>,
    pub(crate) tab: Tab,
    pub(crate) theme: Theme,
    pub(crate) theme_id: String,
    pub(crate) background: Background,
    pub(crate) bg_renderer: BackgroundRenderer,
    pub(crate) theme_toml: String,
    applied_theme: Option<Theme>,
    pub(crate) browser: FileBrowser,
    pub(crate) show_browser: bool,
    pub(crate) notice: Option<Notice>,
    pub(crate) lyrics: LyricsState,
    lyrics_tx: Sender<LyricsMsg>,
    lyrics_rx: Receiver<LyricsMsg>,
    pub(crate) last_lyric_line: Option<usize>,
    pub(crate) devices: Vec<String>,
    pub(crate) fx_draft: Effects,
    pub(crate) cat_animator: CatAnimator,
    pub(crate) bpm: Option<f32>,
    pub(crate) bpm_analyzing: bool,
    bpm_tx: Sender<BpmMsg>,
    bpm_rx: Receiver<BpmMsg>,
    pub(crate) overlay_config: OverlayConfig,
    overlay_shared: Arc<OverlayShared>,
    overlay_tx: Sender<OverlayAction>,
    overlay_rx: Receiver<OverlayAction>,
    pub(crate) search: SearchState,
    search_tx: Sender<SearchMsg>,
    search_rx: Receiver<SearchMsg>,
    download_tx: Sender<DownloadMsg>,
    download_rx: Receiver<DownloadMsg>,
    settings_device: Option<String>,
    settings_state: Option<Settings>,
    settings_dirty: bool,
    settings_changed_at: Instant,
}

impl MusicPlayerApp {
    pub fn new(cc: &CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        let (lyrics_tx, lyrics_rx) = mpsc::channel();
        let (bpm_tx, bpm_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        let (download_tx, download_rx) = mpsc::channel();
        let (loaded, settings_error) = Settings::load();
        let mut player = Player::new(loaded.device.as_deref());
        player.set_volume(loaded.volume);
        player.set_muted(loaded.muted);
        let _ = player.set_effects(loaded.effects.clone());
        let devices = mp_audio::output_devices();
        let theme = settings::theme_from_id(&loaded.theme_id, loaded.custom_theme.as_deref());
        let theme_id = if loaded.theme_id == "custom" && loaded.custom_theme.is_some() {
            "custom".to_string()
        } else if BuiltinTheme::ALL.iter().any(|b| b.id() == loaded.theme_id) {
            loaded.theme_id.clone()
        } else {
            BuiltinTheme::Night.id().to_string()
        };
        let theme_toml = if loaded.theme_toml.is_empty() {
            theme.to_toml().unwrap_or_default()
        } else {
            loaded.theme_toml.clone()
        };
        let background = loaded.background.clone();
        let fx_draft = player.effects().clone();
        let overlay_config = OverlayConfig {
            visible: loaded.overlay_visible,
            click_through: loaded.overlay_click_through,
            position: loaded.overlay_position,
            opacity: loaded.overlay_opacity,
            show_lyrics: loaded.overlay_show_lyrics,
        };
        let overlay_shared = OverlayShared::new(
            theme.clone(),
            overlay_config.clone(),
            OverlayModel::default(),
        );
        let ytdlp = YtDlp::discover();
        let search = SearchState {
            ytdlp_available: ytdlp.is_some(),
            source: Source::YouTubeMusic,
            query: String::new(),
            results: Vec::new(),
            loading: false,
            downloading: None,
            error: None,
            credentials: Credentials {
                spotify_client_id: loaded.spotify_client_id.clone(),
                spotify_client_secret: loaded.spotify_client_secret.clone(),
                spotify_access_token: loaded.spotify_access_token.clone(),
                yandex_token: loaded.yandex_token.clone(),
                yandex_client_id: loaded.yandex_client_id.clone(),
            },
            ytdlp,
            generation: 0,
        };
        let mut app = Self {
            player,
            queue: Queue::new(),
            metas: HashMap::new(),
            meta: TrackMeta::default(),
            track_info: None,
            tab: Tab::Player,
            theme,
            theme_id,
            background,
            bg_renderer: BackgroundRenderer::default(),
            theme_toml,
            applied_theme: None,
            browser: FileBrowser::default(),
            show_browser: false,
            notice: None,
            lyrics: LyricsState::default(),
            lyrics_tx,
            lyrics_rx,
            last_lyric_line: None,
            devices,
            fx_draft,
            cat_animator: CatAnimator::new(),
            bpm: None,
            bpm_analyzing: false,
            bpm_tx,
            bpm_rx,
            overlay_config,
            overlay_shared,
            overlay_tx,
            overlay_rx,
            search,
            search_tx,
            search_rx,
            download_tx,
            download_rx,
            settings_device: loaded.device.clone(),
            settings_state: None,
            settings_dirty: false,
            settings_changed_at: Instant::now(),
        };
        for path in &loaded.queue {
            if path.is_file() {
                app.queue.push(path.clone());
            }
        }
        if let Some(last) = &loaded.last_track {
            if let Some(index) = app.queue.tracks().iter().position(|p| p == last) {
                app.queue.select(index);
            }
        }
        let mut initial = app.collect_settings();
        initial.sanitize();
        app.settings_state = Some(initial);
        if let Some(error) = settings_error {
            app.notify_error(error);
        }
        if let Some(error) = app.player.error().map(str::to_string) {
            app.notify_error(format!("Аудиовыход: {error}"));
        }
        app
    }

    /// Builds a persistable snapshot of the current app state.
    fn collect_settings(&self) -> Settings {
        let credentials = &self.search.credentials;
        Settings {
            theme_id: self.theme_id.clone(),
            custom_theme: if self.theme_id == "custom" {
                Some(self.theme_toml.clone())
            } else {
                None
            },
            theme_toml: self.theme_toml.clone(),
            background: self.background.clone(),
            volume: self.player.volume(),
            muted: self.player.is_muted(),
            device: self.settings_device.clone(),
            effects: self.player.effects().clone(),
            queue: self.queue.tracks().to_vec(),
            last_track: self.queue.current().cloned(),
            overlay_visible: self.overlay_config.visible,
            overlay_click_through: self.overlay_config.click_through,
            overlay_position: self.overlay_config.position,
            overlay_opacity: self.overlay_config.opacity,
            overlay_show_lyrics: self.overlay_config.show_lyrics,
            spotify_client_id: credentials.spotify_client_id.clone(),
            spotify_client_secret: credentials.spotify_client_secret.clone(),
            spotify_access_token: credentials.spotify_access_token.clone(),
            yandex_token: credentials.yandex_token.clone(),
            yandex_client_id: credentials.yandex_client_id.clone(),
        }
    }

    /// Saves the settings immediately (button in the settings tab).
    pub(crate) fn save_settings_now(&mut self) {
        let mut snapshot = self.collect_settings();
        snapshot.sanitize();
        self.settings_state = Some(snapshot.clone());
        self.settings_dirty = false;
        match snapshot.save() {
            Ok(()) => {
                let path = settings::config_path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "config.toml".to_string());
                self.notify(format!("Настройки сохранены: {path}"));
            }
            Err(error) => self.notify_error(format!("Не удалось сохранить настройки: {error}")),
        }
    }

    /// Resets preferences to defaults (keeps the queue and current playback).
    pub(crate) fn reset_settings(&mut self) {
        let defaults = Settings::default();
        self.theme_id = defaults.theme_id.clone();
        self.theme = BuiltinTheme::Night.theme();
        self.theme_toml = self.theme.to_toml().unwrap_or_default();
        self.background = defaults.background.clone();
        self.player.set_volume(defaults.volume);
        self.player.set_muted(defaults.muted);
        self.fx_draft = defaults.effects.clone();
        let _ = self.player.set_effects(defaults.effects.clone());
        self.change_device(defaults.device.clone());
        self.overlay_config = OverlayConfig::default();
        self.search.credentials = Credentials::default();
        self.notify("Настройки сброшены к значениям по умолчанию");
    }

    /// Switches the audio output device (keeps the current track and position).
    pub(crate) fn change_device(&mut self, device: Option<String>) {
        if self.settings_device == device {
            return;
        }
        let current = self.player.current_path().map(Path::to_path_buf);
        let was_playing = self.player.is_playing();
        let position = self.player.position();
        self.settings_device = device.clone();
        self.player.reopen(device.as_deref());
        if let Some(error) = self.player.error().map(str::to_string) {
            self.notify_error(format!("Аудиовыход: {error}"));
            return;
        }
        if let Some(path) = current {
            match self.player.play_file(&path) {
                Ok(info) => {
                    self.track_info = Some(info);
                    self.player.seek_to(position);
                    if !was_playing {
                        self.player.pause();
                    }
                }
                Err(error) => self.notify_error(error.to_string()),
            }
        }
        self.notify(match device {
            Some(name) => format!("Аудиовыход: {name}"),
            None => "Аудиовыход: системный по умолчанию".to_string(),
        });
    }

    /// Debounced autosave: writes `config.toml` 1.2 s after the last change.
    fn autosave_settings(&mut self) {
        let mut current = self.collect_settings();
        current.sanitize();
        if self.settings_state.as_ref() != Some(&current) {
            self.settings_state = Some(current);
            self.settings_dirty = true;
            self.settings_changed_at = Instant::now();
        }
        if self.settings_dirty
            && self.settings_changed_at.elapsed() >= Duration::from_millis(1200)
        {
            self.settings_dirty = false;
            let mut snapshot = self.collect_settings();
            snapshot.sanitize();
            if let Err(error) = snapshot.save() {
                self.notify_error(format!("Не удалось сохранить настройки: {error}"));
            }
        }
    }

    pub(crate) fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            error: false,
            at: Instant::now(),
        });
    }

    pub(crate) fn notify_error(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            error: true,
            at: Instant::now(),
        });
    }

    /// Opens the file browser near the current track (or in the home folder).
    pub(crate) fn open_browser(&mut self) {
        let dir = self
            .player
            .current_path()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf);
        self.browser.open_in(dir);
        self.show_browser = true;
    }

    /// Starts playback of a local file and puts it into the queue.
    pub(crate) fn play_path(&mut self, path: &Path) {
        match self.player.play_file(path) {
            Ok(info) => {
                let idx = self.queue.push(path.to_path_buf());
                self.queue.select(idx);
                self.meta = self
                    .metas
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| TrackMeta::from_path(path));
                self.track_info = Some(info);
                self.last_lyric_line = None;
                self.request_lyrics(path);
                self.start_bpm_analysis(path);
            }
            Err(error) => {
                self.notify_error(error.to_string());
                self.player.stop();
                self.track_info = None;
                self.bpm = None;
                self.bpm_analyzing = false;
            }
        }
    }

    /// Plays the queue item at `index`.
    pub(crate) fn play_index(&mut self, index: usize) {
        if let Some(path) = self.queue.select(index).cloned() {
            self.play_path(&path);
        }
    }

    pub(crate) fn toggle_play(&mut self) {
        if self.player.has_track() {
            self.player.toggle_pause();
        } else if !self.queue.is_empty() {
            let index = self.queue.current_index().unwrap_or(0);
            self.play_index(index);
        }
    }

    fn advance(&mut self, wrap: bool) -> bool {
        let selected = self.queue.next_track().is_some()
            || (wrap && self.queue.select(0).is_some());
        if selected {
            if let Some(path) = self.queue.current().cloned() {
                self.play_path(&path);
                return true;
            }
        }
        false
    }

    pub(crate) fn next(&mut self) {
        if !self.advance(true) && !self.queue.is_empty() {
            self.play_index(0);
        }
    }

    pub(crate) fn prev(&mut self) {
        if self.player.position() > 3.0 {
            self.player.seek_to(0.0);
            return;
        }
        if self.queue.prev_track().is_none() && !self.queue.is_empty() {
            let last = self.queue.len() - 1;
            self.queue.select(last);
        }
        if let Some(path) = self.queue.current().cloned() {
            self.play_path(&path);
        }
    }

    pub(crate) fn stop_playback(&mut self) {
        self.player.stop();
        self.track_info = None;
        self.meta = TrackMeta::default();
        self.lyrics.reset(None);
        self.last_lyric_line = None;
        self.bpm = None;
        self.bpm_analyzing = false;
    }

    pub(crate) fn add_files(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        let before = self.queue.len();
        for file in files {
            self.queue.push(file);
        }
        let added = self.queue.len() - before;
        if added == 0 {
            self.notify("Эти файлы уже есть в очереди");
        } else {
            self.notify(format!("Добавлено в очередь: {added}"));
            if self.tab == Tab::Player {
                self.tab = Tab::Queue;
            }
        }
    }

    pub(crate) fn remove_queue_item(&mut self, index: usize) {
        let removed = self.queue.tracks().get(index).cloned();
        let Some(removed) = removed else { return };
        self.queue.remove(index);
        if self.player.current_path() == Some(removed.as_path()) {
            self.stop_playback();
        }
    }

    pub(crate) fn clear_queue(&mut self) {
        self.queue.clear();
        self.stop_playback();
    }

    /// Replaces the current effects and re-renders the loaded track on the fly.
    pub(crate) fn update_effects(&mut self, fx: Effects) {
        let fx = fx.sanitized();
        self.fx_draft = fx.clone();
        if fx == *self.player.effects() {
            return;
        }
        if let Err(error) = self.player.set_effects(fx) {
            self.notify_error(error.to_string());
        }
    }

    fn start_bpm_analysis(&mut self, path: &Path) {
        self.bpm = None;
        self.bpm_analyzing = true;
        workers::spawn_bpm_estimate(self.bpm_tx.clone(), path.to_path_buf());
    }

    fn poll_overlay(&mut self) {
        while let Ok(action) = self.overlay_rx.try_recv() {
            match action {
                OverlayAction::TogglePlay => self.toggle_play(),
                OverlayAction::Next => self.next(),
                OverlayAction::Prev => self.prev(),
                OverlayAction::Volume(volume) => {
                    self.player.set_volume(volume.clamp(0.0, 1.0));
                }
                OverlayAction::ToggleMute => self.player.toggle_mute(),
                OverlayAction::Close => self.overlay_config.visible = false,
                OverlayAction::Moved([x, y]) => {
                    self.overlay_config.position = Some([x, y]);
                }
            }
        }
    }

    fn sync_overlay(&mut self, ctx: &Context) {
        self.overlay_shared.set_theme(self.theme.clone());
        self.overlay_shared.set_config(self.overlay_config.clone());
        let position = self.player.position();
        let lyric = if self.overlay_config.show_lyrics {
            match &self.lyrics.kind {
                Some(LyricsKind::Synced(lyrics)) => lyrics.line_at(position).map(|index| LyricView {
                    text: lyrics.lines[index].text.clone(),
                    fill: lyrics.line_progress(index, position),
                }),
                _ => None,
            }
        } else {
            None
        };
        let model = OverlayModel {
            title: self.meta.title.clone(),
            artist: self.meta.artist.clone(),
            position,
            duration: self.player.duration(),
            playing: self.player.is_playing(),
            has_track: self.player.has_track(),
            volume: self.player.volume(),
            muted: self.player.is_muted(),
            lyric,
        };
        self.overlay_shared.set_model(model);
        mp_overlay::show(ctx, &self.overlay_shared, &self.overlay_tx);
    }

    /// Starts an online search in a worker thread.
    pub(crate) fn start_search(&mut self) {
        if self.search.loading {
            return;
        }
        let query = self.search.query.trim().to_string();
        if query.is_empty() {
            self.search.error = Some("Введите поисковый запрос".to_string());
            return;
        }
        if self.search.ytdlp.is_none() {
            self.search.ytdlp = YtDlp::discover();
            self.search.ytdlp_available = self.search.ytdlp.is_some();
        }
        self.search.generation = self.search.generation.wrapping_add(1);
        self.search.loading = true;
        self.search.error = None;
        self.search.results.clear();
        workers::spawn_search(
            self.search_tx.clone(),
            self.search.generation,
            self.search.ytdlp.clone(),
            self.search.source,
            query,
            self.search.credentials.clone(),
        );
    }

    /// Downloads a search result with yt-dlp into the XDG cache and plays it.
    pub(crate) fn start_download(&mut self, result: &SearchResult) {
        if self.search.downloading.is_some() {
            return;
        }
        let Some(ytdlp) = self.search.ytdlp.clone() else {
            let message = "yt-dlp не найден в PATH — скачивание недоступно".to_string();
            self.search.error = Some(message.clone());
            self.notify_error(message);
            return;
        };
        self.search.error = None;
        self.search.downloading = Some(result.url.clone());
        let out_dir = download_cache_dir();
        workers::spawn_download(
            self.download_tx.clone(),
            ytdlp,
            result.url.clone(),
            out_dir,
        );
    }

    fn poll_workers(&mut self) {
        while let Ok(msg) = self.search_rx.try_recv() {
            if msg.generation != self.search.generation {
                continue;
            }
            self.search.loading = false;
            match msg.result {
                Ok(results) => {
                    self.search.error = None;
                    self.search.results = results;
                }
                Err(error) => {
                    self.search.results.clear();
                    self.search.error = Some(error);
                }
            }
        }
        while let Ok(msg) = self.download_rx.try_recv() {
            if self.search.downloading.as_deref() != Some(msg.url.as_str()) {
                continue;
            }
            self.search.downloading = None;
            match msg.result {
                Ok(path) => {
                    self.metas
                        .entry(path.clone())
                        .or_insert_with(|| TrackMeta::from_path(&path));
                    self.notify(format!("Скачано: {}", path.display()));
                    self.play_path(&path);
                    self.tab = Tab::Player;
                }
                Err(error) => {
                    self.search.error = Some(error.clone());
                    self.notify_error(error);
                }
            }
        }
        while let Ok(msg) = self.bpm_rx.try_recv() {
            if self.player.current_path() == Some(msg.path.as_path()) {
                self.bpm = msg.bpm;
                self.bpm_analyzing = false;
            }
        }
        while let Ok(msg) = self.lyrics_rx.try_recv() {
            if self.lyrics.path.as_deref() != Some(msg.path.as_path()) {
                continue;
            }
            self.lyrics.loading = false;
            match msg.result {
                Ok(Some(remote)) => self.apply_remote_lyrics(remote),
                Ok(None) => {
                    self.lyrics.kind = None;
                    self.lyrics.source = None;
                    self.lyrics.status = Some("Текст не найден на LRCLIB".to_string());
                }
                Err(error) => {
                    self.lyrics.kind = None;
                    self.lyrics.source = None;
                    self.lyrics.status = Some(format!("Не удалось загрузить текст: {error}"));
                }
            }
        }
    }

    fn apply_remote_lyrics(&mut self, remote: RemoteLyrics) {
        if let Some(synced) = &remote.synced {
            let parsed = parse_lrc(synced);
            if !parsed.is_empty() {
                self.lyrics.kind = Some(LyricsKind::Synced(parsed));
                self.lyrics.source = Some("LRCLIB · синхронный".to_string());
                self.lyrics.status = None;
                self.last_lyric_line = None;
                return;
            }
        }
        if let Some(plain) = &remote.plain {
            let lines: Vec<String> = plain
                .lines()
                .map(|l| l.trim_end().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if !lines.is_empty() {
                self.lyrics.kind = Some(LyricsKind::Plain(lines));
                self.lyrics.source = Some("LRCLIB · текст".to_string());
                self.lyrics.status = None;
                return;
            }
        }
        self.lyrics.kind = None;
        self.lyrics.source = None;
        self.lyrics.status = Some(if remote.instrumental {
            "Инструментальная композиция (LRCLIB)".to_string()
        } else {
            "Текст не найден на LRCLIB".to_string()
        });
    }

    /// Looks for a local `.lrc` next to the track, otherwise asks LRCLIB.
    fn request_lyrics(&mut self, path: &Path) {
        self.lyrics.reset(Some(path.to_path_buf()));
        self.last_lyric_line = None;

        for ext in ["lrc", "LRC"] {
            let candidate = path.with_extension(ext);
            if candidate.is_file() {
                if let Ok(text) = std::fs::read_to_string(&candidate) {
                    let parsed = parse_lrc(&text);
                    if !parsed.is_empty() {
                        self.lyrics.kind = Some(LyricsKind::Synced(parsed));
                        self.lyrics.source = Some("локальный .lrc".to_string());
                        self.lyrics.loading = false;
                        return;
                    }
                }
            }
        }
        self.fetch_remote_lyrics(path);
    }

    /// Refreshes lyrics from LRCLIB (button in the lyrics tab).
    pub(crate) fn refresh_lyrics(&mut self) {
        let Some(path) = self.lyrics.path.clone() else { return };
        self.lyrics.kind = None;
        self.lyrics.status = None;
        self.lyrics.source = None;
        self.last_lyric_line = None;
        self.fetch_remote_lyrics(&path);
    }

    fn fetch_remote_lyrics(&mut self, path: &Path) {
        let meta = self
            .metas
            .get(path)
            .cloned()
            .unwrap_or_else(|| TrackMeta::from_path(path));
        let title = if self.meta.title.is_empty() {
            meta.title.clone()
        } else {
            self.meta.title.clone()
        };
        let artist = if self.meta.artist.is_empty() {
            meta.artist.clone()
        } else {
            self.meta.artist.clone()
        };
        let duration = self.track_info.as_ref().map(|i| i.duration_secs);
        let query = TrackQuery {
            title: title.clone(),
            artist,
            album: self.meta.album.clone(),
            duration_secs: duration,
        };
        self.lyrics.loading = true;
        self.lyrics.status = Some("Поиск текста на LRCLIB…".to_string());
        workers::spawn_lyrics_fetch(self.lyrics_tx.clone(), path.to_path_buf(), query);
    }

    fn poll_playback(&mut self) {
        if self.player.has_track() && self.player.track_ended() {
            let wrap = self.queue.len() > 1;
            if !self.advance(wrap) {
                // End of a one-track queue.
                self.stop_playback();
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (space, open, next, prev, left, right) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space) && i.modifiers.is_none(),
                i.modifiers.command && i.key_pressed(egui::Key::O),
                i.modifiers.command && i.key_pressed(egui::Key::ArrowRight),
                i.modifiers.command && i.key_pressed(egui::Key::ArrowLeft),
                !i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::ArrowLeft),
                !i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if space {
            self.toggle_play();
        }
        if open {
            self.open_browser();
        }
        if next {
            self.next();
        }
        if prev {
            self.prev();
        }
        if self.player.has_track() {
            if left {
                self.player.seek_by(-5.0);
            }
            if right {
                self.player.seek_by(5.0);
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.label(RichText::new("Music Player").strong().size(17.0).color(c32(theme.accent)));
            ui.add_space(14.0);
            for tab in Tab::ALL {
                if ui.selectable_label(self.tab == tab, tab.label()).clicked() {
                    self.tab = tab;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Тема: {}", theme.name))
                        .small()
                        .color(c32(theme.text_muted)),
                );
                let overlay_on = self.overlay_config.visible;
                let overlay_label = if overlay_on {
                    "Оверлей: вкл"
                } else {
                    "Оверлей: выкл"
                };
                if ui
                    .selectable_label(overlay_on, overlay_label)
                    .on_hover_text(
                        "Отдельное прозрачное окно поверх всех окон. Перетаскивается за заголовок, перерисовывается раз в секунду.",
                    )
                    .clicked()
                {
                    self.overlay_config.visible = !overlay_on;
                }
            });
        });
    }

    fn transport_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let position = self.player.position();
        let duration = self.player.duration();
        let has_track = self.player.has_track();
        let title = if self.meta.title.is_empty() {
            "Ничего не играет".to_string()
        } else {
            self.meta.title.clone()
        };
        let artist = if self.meta.artist.is_empty() {
            String::new()
        } else {
            format!(" — {}", self.meta.artist)
        };

        // Row 1: title + time + seek bar.
        ui.horizontal(|ui| {
            let label = format!("{title}{artist}");
            let max_w = (ui.available_width() * 0.34).clamp(140.0, 320.0);
            ui.add_sized(
                [max_w, 18.0],
                egui::Label::new(
                    RichText::new(label)
                        .strong()
                        .color(if has_track { c32(theme.text) } else { c32(theme.text_muted) }),
                )
                .truncate(),
            );
            let time = format!(
                "{} / {}",
                ui::format_time(position),
                ui::format_time(duration)
            );
            ui.label(RichText::new(time).small().color(c32(theme.text_muted)));
            if let Some(target) = ui::seek_bar(ui, position, duration, &theme) {
                self.player.seek_to(target);
            }
        });

        // Row 2: transport + volume + status.
        ui.horizontal(|ui| {
            let has_queue = !self.queue.is_empty();
            if ui::icon_button(ui, ui::Icon::Prev, 32.0, &theme, false, has_queue).clicked() {
                self.prev();
            }
            let playing = self.player.is_playing();
            let main_icon = if playing { ui::Icon::Pause } else { ui::Icon::Play };
            if ui::icon_button(ui, main_icon, 40.0, &theme, true, has_track || has_queue).clicked() {
                self.toggle_play();
            }
            if ui::icon_button(ui, ui::Icon::Next, 32.0, &theme, false, has_queue).clicked() {
                self.next();
            }
            if ui::icon_button(ui, ui::Icon::Stop, 32.0, &theme, false, has_track).clicked() {
                self.stop_playback();
            }

            ui.add_space(10.0);
            let muted = self.player.is_muted();
            let mute_icon = if muted { ui::Icon::Mute } else { ui::Icon::Volume };
            if ui::icon_button(ui, mute_icon, 30.0, &theme, false, true).clicked() {
                self.player.toggle_mute();
            }
            let mut volume = self.player.volume();
            ui.spacing_mut().slider_width = 110.0;
            if ui
                .add(egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false))
                .on_hover_text("Громкость")
                .changed()
            {
                self.player.set_volume(volume);
            }
            ui.label(
                RichText::new(format!("{:>3}%", (self.player.effective_volume() * 100.0).round() as u32))
                    .small()
                    .color(c32(theme.text_muted)),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fx = self.player.effects();
                let fx_text = if fx.is_active() {
                    "Эффекты: вкл"
                } else {
                    "Эффекты: выкл"
                };
                ui.label(RichText::new(fx_text).small().color(c32(theme.text_muted)));
                if self.player.error().is_some() {
                    ui.label(
                        RichText::new("нет аудиовыхода")
                            .small()
                            .color(ui.visuals().error_fg_color),
                    );
                }
            });
        });
    }

    fn browser_window(&mut self, ctx: &Context) {
        if !self.show_browser {
            return;
        }
        let mut open = self.show_browser;
        let action = self.browser.show(ctx, &mut open);
        self.show_browser = open;
        match action {
            Some(BrowserAction::Play(path)) => {
                self.show_browser = false;
                self.play_path(&path);
            }
            Some(BrowserAction::Add(files)) => self.add_files(files),
            None => {}
        }
    }

    fn notice_ui(&mut self, ctx: &Context) {
        let Some(notice) = &self.notice else { return };
        let age = notice.at.elapsed();
        if age > Duration::from_secs(7) {
            self.notice = None;
            return;
        }
        let text = notice.text.clone();
        let is_error = notice.error;
        let remaining = Duration::from_secs(7).saturating_sub(age);
        let theme = self.theme.clone();
        let (fill, stroke, text_color) = if is_error {
            (
                egui::Color32::from_rgb(0x5C, 0x1A, 0x1A),
                egui::Color32::from_rgb(0xFF, 0x6B, 0x6B),
                egui::Color32::from_rgb(0xFF, 0xE4, 0xE4),
            )
        } else {
            (
                c32a(theme.panel_bg, 0.97),
                c32(theme.accent),
                c32(theme.text),
            )
        };
        egui::Area::new(Id::new("notice"))
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -96.0])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0_f32, stroke))
                    .corner_radius(8.0)
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).color(text_color));
                    });
            });
        ctx.request_repaint_after(remaining.min(Duration::from_millis(250)));
    }
}

impl eframe::App for MusicPlayerApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_workers();
        self.poll_overlay();
        self.poll_playback();
        self.handle_shortcuts(ctx);

        if self.applied_theme.as_ref() != Some(&self.theme) {
            theme_ext::apply_theme(ctx, &self.theme);
            self.applied_theme = Some(self.theme.clone());
        }
        let theme = self.theme.clone();
        let screen = ctx.screen_rect();
        self.bg_renderer.paint(ctx, screen, &theme, &self.background);

        egui::TopBottomPanel::top("top-bar")
            .frame(
                Frame::new()
                    .fill(c32a(theme.window_bg_alt, 0.88))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| self.top_bar(ui));

        egui::TopBottomPanel::bottom("transport")
            .frame(
                Frame::new()
                    .fill(c32a(theme.panel_bg, 0.92))
                    .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.7)))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| self.transport_bar(ui));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| match self.tab {
                Tab::Player => ui::player::show(self, ui),
                Tab::Queue => ui::queue::show(self, ui),
                Tab::Lyrics => ui::lyrics::show(self, ui),
                Tab::Effects => ui::effects::show(self, ui),
                Tab::Themes => ui::themes::show(self, ui),
                Tab::Cat => ui::cat::show(self, ui),
                Tab::Search => ui::search::show(self, ui),
                Tab::Settings => ui::settings::show(self, ui),
            });

        self.browser_window(ctx);
        self.notice_ui(ctx);
        self.sync_overlay(ctx);
        self.autosave_settings();

        let wait = if self.player.is_playing() {
            Duration::from_millis(50)
        } else {
            Duration::from_millis(250)
        };
        ctx.request_repaint_after(wait);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let mut snapshot = self.collect_settings();
        snapshot.sanitize();
        let _ = snapshot.save();
    }
}

/// Directory where yt-dlp downloads are cached (`$XDG_CACHE_HOME/music-player/downloads`).
fn download_cache_dir() -> PathBuf {
    directories::ProjectDirs::from("io", "MusicPlayer", "music-player")
        .map(|dirs| dirs.cache_dir().join("downloads"))
        .unwrap_or_else(|| std::env::temp_dir().join("music-player-downloads"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_from_file_name() {
        let m = TrackMeta::from_path(Path::new("/music/Artist Name - Cool_Song.mp3"));
        assert_eq!(m.artist, "Artist Name");
        assert_eq!(m.title, "Cool Song");
        let m = TrackMeta::from_path(Path::new("/music/just_a_title.flac"));
        assert_eq!(m.artist, "");
        assert_eq!(m.title, "just a title");
        let m = TrackMeta::from_path(Path::new("/music/ - weird.ogg"));
        assert_eq!(m.title, "- weird");
    }
}
