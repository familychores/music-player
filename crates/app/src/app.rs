//! Application state, layout and orchestration of the egui app.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::CreationContext;
use egui::{Align2, Color32, Context, Frame, Id, Margin, RichText, Stroke};
use mp_audio::{Effects, Player, Queue, TrackInfo};
use mp_overlay::{OverlayAction, OverlayConfig, OverlayModel, OverlayShared};
use mp_theme::{Background, BuiltinTheme, Theme};

use crate::background::BackgroundRenderer;
use crate::browser::{BrowserAction, FileBrowser};
use crate::cover::{self, CoverArt, ThumbCache};
use crate::download::{self, DownloadMsg};
use crate::image_picker::{ImagePick, ImagePicker};
use crate::settings::{self, Settings};
use crate::theme_art;
use crate::theme_ext::{self, c32, c32a};
use crate::ui::{self, Icon};
use crate::weather::{self, Weather};
use crate::workers::{self, PrepareMsg};

/// Tabs of the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Player,
    Effects,
    Themes,
    Settings,
}

impl Tab {
    pub(crate) const ALL: [Tab; 4] = [Tab::Player, Tab::Effects, Tab::Themes, Tab::Settings];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Player => "Плеер",
            Self::Effects => "Эффекты",
            Self::Themes => "Темы",
            Self::Settings => "Настройки",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::Player => Icon::Home,
            Self::Effects => Icon::Sliders,
            Self::Themes => Icon::Palette,
            Self::Settings => Icon::Gear,
        }
    }
}

/// Sub-tabs of the "Темы" tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemeSection {
    All,
    Background,
    Custom,
}

impl ThemeSection {
    pub(crate) const ALL: [ThemeSection; 3] = [
        ThemeSection::All,
        ThemeSection::Background,
        ThemeSection::Custom,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "Все темы",
            Self::Background => "Фон окна",
            Self::Custom => "Своя тема",
        }
    }
}

/// Track metadata shown in the UI (from the file name or an online result).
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

/// What the in-flight preparation worker is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PrepKind {
    /// A newly selected track (old playback has been stopped).
    #[default]
    NewTrack,
    /// Re-rendering the loaded track after an effect or device change.
    ReRender,
}

/// What the image picker is choosing an image for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageTarget {
    Cover,
    Background,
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
    pub(crate) theme_section: ThemeSection,
    pub(crate) pig_preview: Option<egui::TextureHandle>,
    tab_anim_start: Option<Instant>,
    tab_anim_dir: f32,
    pub(crate) theme: Theme,
    pub(crate) theme_id: String,
    pub(crate) background: Background,
    pub(crate) weather: Weather,
    pub(crate) weather_intensity: f32,
    pub(crate) bg_renderer: BackgroundRenderer,
    pub(crate) theme_toml: String,
    applied_theme: Option<Theme>,
    pub(crate) browser: FileBrowser,
    pub(crate) show_browser: bool,
    pub(crate) notice: Option<Notice>,
    pub(crate) devices: Vec<String>,
    pub(crate) fx_draft: Effects,
    pub(crate) overlay_config: OverlayConfig,
    overlay_shared: Arc<OverlayShared>,
    overlay_tx: Sender<OverlayAction>,
    overlay_rx: Receiver<OverlayAction>,
    overlay_cover_key: Option<Option<String>>,
    settings_device: Option<String>,
    settings_state: Option<Settings>,
    settings_dirty: bool,
    settings_changed_at: Instant,
    pub(crate) covers: HashMap<String, PathBuf>,
    pub(crate) durations: HashMap<PathBuf, f64>,
    pub(crate) cover_art: CoverArt,
    pub(crate) thumbs: ThumbCache,
    embedded_covers: cover::EmbeddedCoverCache,
    image_picker: ImagePicker,
    image_target: Option<ImageTarget>,
    // --- background playback preparation ---
    prep_tx: Sender<PrepareMsg>,
    prep_rx: Receiver<PrepareMsg>,
    prep_generation: u64,
    pub(crate) preparing: bool,
    prep_kind: PrepKind,
    pending_path: Option<PathBuf>,
    pending_position: Option<f64>,
    pending_playing: bool,
    pending_effects: Effects,
    // --- online link downloads ---
    download_tx: Sender<DownloadMsg>,
    download_rx: Receiver<DownloadMsg>,
    download_open: bool,
    download_url: String,
    download_busy: bool,
    download_status: Option<(String, bool)>,
    ytdlp_available: bool,
    ffmpeg_available: bool,
    pub(crate) repeat: bool,
    // --- vinyl animation ---
    pub(crate) vinyl_angle: f32,
    pub(crate) vinyl_velocity: f32,
}

impl MusicPlayerApp {
    pub fn new(cc: &CreationContext<'_>) -> Self {
        crate::fonts::install(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        let (prep_tx, prep_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        let (download_tx, download_rx) = mpsc::channel();
        let (loaded, settings_error) = Settings::load();
        let mut player = Player::new(loaded.device.as_deref());
        player.set_volume(loaded.volume);
        player.set_muted(loaded.muted);
        let devices = mp_audio::output_devices();

        let theme = settings::theme_from_id(&loaded.theme_id, loaded.custom_theme.as_deref());
        let theme_id = if loaded.theme_id == "custom" && loaded.custom_theme.is_some() {
            "custom".to_string()
        } else if BuiltinTheme::ALL.iter().any(|b| b.id() == loaded.theme_id) {
            loaded.theme_id.clone()
        } else {
            BuiltinTheme::Dark.id().to_string()
        };
        let theme_toml = if loaded.theme_toml.is_empty() {
            theme.to_toml().unwrap_or_default()
        } else {
            loaded.theme_toml.clone()
        };
        let mut background = loaded.background.clone();
        let mut theme_error: Option<String> = None;
        if theme_id == BuiltinTheme::VietnamPig.id() {
            let needs_artwork = match &background {
                Background::ThemeDefault => true,
                Background::Image { path, .. } => {
                    path.as_os_str().is_empty() || theme_art::is_pig_cache_path(path)
                }
                _ => false,
            };
            if needs_artwork {
                match theme_art::pig_background() {
                    Ok(bg) => background = bg,
                    Err(error) => theme_error = Some(error),
                }
            }
        } else if matches!(
            &background,
            Background::Image { path, .. } if theme_art::is_pig_cache_path(path)
        ) {
            background = Background::ThemeDefault;
        }
        let fx_draft = loaded.effects.clone().sanitized();
        // The overlay never appears on its own at startup; it is shown from
        // the player rail or the Settings tab.
        let overlay_config = OverlayConfig {
            visible: false,
            click_through: loaded.overlay_click_through,
            opacity: loaded.overlay_opacity,
        };
        let overlay_shared = OverlayShared::new(
            theme.clone(),
            overlay_config.clone(),
            OverlayModel::default(),
        );
        let mut app = Self {
            player,
            queue: Queue::new(),
            metas: HashMap::new(),
            meta: TrackMeta::default(),
            track_info: None,
            tab: Tab::Player,
            theme_section: ThemeSection::All,
            pig_preview: None,
            tab_anim_start: None,
            tab_anim_dir: 1.0,
            theme,
            theme_id,
            background,
            weather: loaded.weather,
            weather_intensity: loaded.weather_intensity,
            bg_renderer: BackgroundRenderer::default(),
            theme_toml,
            applied_theme: None,
            browser: FileBrowser::default(),
            show_browser: false,
            notice: None,
            devices,
            fx_draft: fx_draft.clone(),
            overlay_config,
            overlay_shared,
            overlay_tx,
            overlay_rx,
            overlay_cover_key: None,
            settings_device: loaded.device.clone(),
            settings_state: None,
            settings_dirty: false,
            settings_changed_at: Instant::now(),
            covers: loaded.covers.clone(),
            durations: HashMap::new(),
            cover_art: CoverArt::default(),
            thumbs: ThumbCache::default(),
            embedded_covers: cover::EmbeddedCoverCache::default(),
            image_picker: ImagePicker::default(),
            image_target: None,
            prep_tx,
            prep_rx,
            prep_generation: 0,
            preparing: false,
            prep_kind: PrepKind::NewTrack,
            pending_path: None,
            pending_position: None,
            pending_playing: false,
            pending_effects: fx_draft,
            download_tx,
            download_rx,
            download_open: false,
            download_url: String::new(),
            download_busy: false,
            download_status: None,
            ytdlp_available: false,
            ffmpeg_available: false,
            repeat: loaded.repeat,
            vinyl_angle: 0.0,
            vinyl_velocity: 0.0,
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
        if let Some(error) = theme_error {
            app.notify_error(error);
        }
        if let Some(error) = app.player.error().map(str::to_string) {
            app.notify_error(format!("Аудиовыход: {error}"));
        }
        app
    }

    // ------------------------------------------------------------------
    // UI-level playback state (covers the short preparation window)
    // ------------------------------------------------------------------

    /// Whether playback is desired right now (also true while preparing).
    pub(crate) fn is_playing(&self) -> bool {
        if self.preparing {
            self.pending_playing
        } else {
            self.player.is_playing()
        }
    }

    /// Whether a track is loaded or being prepared.
    pub(crate) fn has_track(&self) -> bool {
        self.player.has_track() || self.preparing
    }

    /// Path of the current track (including one being prepared).
    pub(crate) fn current_track(&self) -> Option<PathBuf> {
        if self.preparing {
            self.pending_path.clone()
        } else {
            self.player.current_path().map(Path::to_path_buf)
        }
    }

    /// Position shown in the UI (keeps the requested start position while a
    /// new track is prepared, and follows the old audio during a re-render).
    pub(crate) fn display_position(&self) -> f64 {
        if self.preparing {
            if self.prep_kind == PrepKind::NewTrack {
                self.pending_position.unwrap_or(0.0)
            } else if self.player.has_track() {
                self.player.position()
            } else {
                self.pending_position.unwrap_or(0.0)
            }
        } else {
            self.player.position()
        }
    }

    /// Duration shown in the UI (known duration of the loaded or selected
    /// track, or 0 while unknown).
    pub(crate) fn display_duration(&self) -> f64 {
        if self.preparing && self.prep_kind == PrepKind::NewTrack {
            return self
                .track_info
                .as_ref()
                .map(|i| i.duration_secs)
                .unwrap_or(0.0);
        }
        if self.player.duration() > 0.0 {
            return self.player.duration();
        }
        if let Some(duration) = self.track_info.as_ref().map(|i| i.duration_secs) {
            if duration > 0.0 {
                return duration;
            }
        }
        self.display_track()
            .and_then(|path| self.durations.get(&path).copied())
            .unwrap_or(0.0)
    }

    /// Track whose metadata and cover should be shown in the UI: the loaded
    /// (or loading) track, or the highlighted playlist entry when idle.
    pub(crate) fn display_track(&self) -> Option<PathBuf> {
        self.current_track()
            .or_else(|| self.queue.current().cloned())
    }

    /// Cover image path for any track (manual cover, embedded artwork, then
    /// folder art). Embedded extraction is memoised.
    pub(crate) fn cover_for_track(&mut self, track: &Path) -> Option<PathBuf> {
        cover::resolve_track_cover_cached(track, &self.covers, &mut self.embedded_covers)
    }

    // ------------------------------------------------------------------
    // Settings
    // ------------------------------------------------------------------

    /// Builds a persistable snapshot of the current app state.
    fn collect_settings(&self) -> Settings {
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
            effects: self.fx_draft.clone().sanitized(),
            repeat: self.repeat,
            queue: self.queue.tracks().to_vec(),
            last_track: self.queue.current().cloned(),
            covers: self.covers.clone(),
            overlay_click_through: self.overlay_config.click_through,
            overlay_opacity: self.overlay_config.opacity,
            weather: self.weather,
            weather_intensity: self.weather_intensity,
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
        self.theme = BuiltinTheme::Dark.theme();
        self.theme_toml = self.theme.to_toml().unwrap_or_default();
        self.background = defaults.background.clone();
        self.player.set_volume(defaults.volume);
        self.player.set_muted(defaults.muted);
        self.covers.clear();
        self.thumbs.clear();
        self.embedded_covers.clear();
        self.cover_art = CoverArt::default();
        self.repeat = defaults.repeat;
        self.overlay_config = OverlayConfig::default();
        self.weather = defaults.weather;
        self.weather_intensity = defaults.weather_intensity;
        self.fx_draft = defaults.effects.clone();
        if self.preparing || self.player.has_track() {
            self.update_effects(defaults.effects);
        } else {
            self.pending_effects = defaults.effects;
        }
        self.change_device(defaults.device.clone());
        self.notify("Настройки сброшены к значениям по умолчанию");
    }

    // ------------------------------------------------------------------
    // Navigation and themes
    // ------------------------------------------------------------------

    /// Switches the main tab and starts the short fade/slide transition.
    pub(crate) fn set_tab(&mut self, tab: Tab) {
        if self.tab == tab {
            return;
        }
        let old_index = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0);
        let new_index = Tab::ALL.iter().position(|t| *t == tab).unwrap_or(old_index);
        self.tab_anim_dir = if new_index >= old_index { 1.0 } else { -1.0 };
        self.tab = tab;
        self.tab_anim_start = Some(Instant::now());
    }

    /// Current tab content opacity and vertical slide offset (ease-out).
    fn tab_animation(&self) -> (f32, f32) {
        let Some(start) = self.tab_anim_start else {
            return (1.0, 0.0);
        };
        let progress = (start.elapsed().as_secs_f32() / 0.20).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - progress).powi(3);
        (
            0.20 + 0.80 * eased,
            (1.0 - eased) * 10.0 * self.tab_anim_dir,
        )
    }

    /// True while the tab transition still needs repaints.
    fn tab_animating(&self) -> bool {
        self.tab_anim_start
            .is_some_and(|start| start.elapsed() < Duration::from_millis(220))
    }

    /// Whether the current background is owned by the theme switching logic
    /// (default theme background or the bundled pig artwork).
    fn background_is_theme_owned(&self) -> bool {
        match &self.background {
            Background::ThemeDefault => true,
            Background::Image { path, .. } => theme_art::is_pig_cache_path(path),
            _ => false,
        }
    }

    /// Applies a built-in theme. Themed backgrounds follow the theme; a
    /// custom user background (image / solid / gradient) is kept as is.
    pub(crate) fn select_builtin_theme(&mut self, builtin: BuiltinTheme) {
        self.theme = builtin.theme();
        self.theme_id = builtin.id().to_string();
        self.theme_toml = self.theme.to_toml().unwrap_or_default();
        if builtin.has_artwork() {
            match theme_art::pig_background() {
                Ok(background) => self.background = background,
                Err(error) => self.notify_error(error),
            }
        } else if self.background_is_theme_owned() {
            self.background = Background::ThemeDefault;
        }
        self.notify(format!("Тема: {}", builtin.label()));
    }

    /// Applies an edited theme as the saved user theme (`custom`). Theme-owned
    /// backgrounds (default gradient / bundled pig photo) fall back to the
    /// neutral theme background so the custom palette is fully visible.
    pub(crate) fn apply_custom_theme(&mut self, theme: Theme) {
        self.theme = theme.sanitized();
        self.theme_id = "custom".to_string();
        self.theme_toml = self.theme.to_toml().unwrap_or_default();
        if self.background_is_theme_owned() {
            self.background = Background::ThemeDefault;
        }
    }

    /// Switches the audio output device (keeps the current track and position).
    pub(crate) fn change_device(&mut self, device: Option<String>) {
        if self.settings_device == device {
            return;
        }
        let current = self.current_track();
        let was_playing = self.is_playing();
        let position = if self.preparing {
            self.pending_position
        } else {
            Some(self.player.position())
        };
        let kind = if self.preparing {
            self.prep_kind
        } else {
            PrepKind::ReRender
        };
        self.settings_device = device.clone();
        if self.preparing {
            self.player.stop();
        }
        self.player.reopen(device.as_deref());
        if let Some(error) = self.player.error().map(str::to_string) {
            self.notify_error(format!("Аудиовыход: {error}"));
            return;
        }
        if let Some(path) = current {
            self.start_prepare(kind, path, position, was_playing);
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
        if self.settings_dirty && self.settings_changed_at.elapsed() >= Duration::from_millis(1200)
        {
            self.settings_dirty = false;
            let mut snapshot = self.collect_settings();
            snapshot.sanitize();
            if let Err(error) = snapshot.save() {
                self.notify_error(format!("Не удалось сохранить настройки: {error}"));
            }
        }
    }

    // ------------------------------------------------------------------
    // Notifications & modals
    // ------------------------------------------------------------------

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
            .current_track()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        self.browser.open_in(dir);
        self.show_browser = true;
    }

    /// Opens the image picker for the current track's cover.
    pub(crate) fn pick_cover(&mut self) {
        if !self.has_track() {
            self.notify("Сначала включите трек, затем выберите для него обложку");
            return;
        }
        let dir = self
            .current_track()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        self.image_target = Some(ImageTarget::Cover);
        self.image_picker.open_in("Выбрать обложку трека", dir);
    }

    /// Opens the image picker for the window background.
    pub(crate) fn pick_background(&mut self) {
        let dir = match &self.background {
            Background::Image { path, .. } => path.parent().map(Path::to_path_buf),
            _ => None,
        };
        let dir = dir.filter(|p| p.is_dir());
        self.image_target = Some(ImageTarget::Background);
        self.image_picker
            .open_in("Выбрать фон окна (PNG / JPEG / GIF)", dir);
    }

    fn image_picker_window(&mut self, ctx: &Context) {
        let Some(pick) = self.image_picker.show(ctx) else {
            return;
        };
        let target = self.image_target.take();
        if let ImagePick::Choose(path) = pick {
            match target {
                Some(ImageTarget::Cover) => self.set_cover_path(path),
                Some(ImageTarget::Background) => {
                    self.set_background_image(path);
                    self.notify("Фон окна обновлён");
                }
                None => {}
            }
        }
    }

    /// Sets the background to an image or animated GIF.
    pub(crate) fn set_background_image(&mut self, path: PathBuf) {
        self.background = Background::Image {
            path,
            dim: 0.30,
            blur: 0.0,
        };
    }

    /// Assigns a cover image to the current track (validates the file header).
    pub(crate) fn set_cover_path(&mut self, path: PathBuf) {
        if image::image_dimensions(&path).is_err() {
            self.notify_error(format!(
                "Не удалось прочитать изображение {} (нужен PNG, JPEG или GIF)",
                path.display()
            ));
            return;
        }
        let Some(track) = self.current_track() else {
            self.notify("Сначала включите трек, затем выберите для него обложку");
            return;
        };
        self.covers
            .insert(track.to_string_lossy().into_owned(), path.clone());
        self.cover_art = CoverArt::default();
        self.notify("Обложка трека установлена");
    }

    /// Forgets all manual covers and memoised embedded artwork.
    pub(crate) fn forget_all_covers(&mut self) {
        self.covers.clear();
        self.embedded_covers.clear();
        self.thumbs.clear();
        self.cover_art = CoverArt::default();
        self.overlay_cover_key = None;
        self.notify("Обложки треков сброшены");
    }

    /// Removes the manual cover of the current track (embedded/folder art still works).
    pub(crate) fn clear_current_cover(&mut self) {
        let Some(track) = self.current_track() else {
            return;
        };
        let key = track.to_string_lossy().into_owned();
        if self.covers.remove(&key).is_some() {
            self.cover_art = CoverArt::default();
            self.notify("Ручная обложка убрана");
        } else {
            self.notify("У этого трека нет ручной обложки");
        }
    }

    /// Opens the "download by link" window and probes yt-dlp/ffmpeg.
    pub(crate) fn open_download(&mut self) {
        self.refresh_download_tools();
        self.download_open = true;
    }

    fn refresh_download_tools(&mut self) {
        self.ytdlp_available = download::has_ytdlp();
        self.ffmpeg_available = download::has_ffmpeg();
    }

    fn start_download(&mut self) {
        if self.download_busy {
            return;
        }
        match download::validate_url(&self.download_url) {
            Ok(url) => {
                self.refresh_download_tools();
                let dest_dir = download::default_download_dir();
                self.download_busy = true;
                self.download_url = url.clone();
                self.download_status = Some(("Скачивание…".to_string(), false));
                download::spawn_download(self.download_tx.clone(), url, dest_dir);
            }
            Err(error) => {
                self.download_status = Some((error, true));
            }
        }
    }

    fn poll_downloads(&mut self) {
        while let Ok(msg) = self.download_rx.try_recv() {
            self.download_busy = false;
            match msg.result {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    self.download_status = Some((format!("Готово: {name}"), false));
                    self.download_url.clear();
                    self.refresh_download_tools();
                    self.add_files(vec![path.clone()]);
                    self.play_path(&path);
                    self.notify("Трек скачан и добавлен в плейлист");
                }
                Err(error) => {
                    self.refresh_download_tools();
                    self.download_status = Some((error.clone(), true));
                    self.notify_error(format!("Загрузка по ссылке: {error}"));
                }
            }
        }
    }

    fn download_window(&mut self, ctx: &Context) {
        if !self.download_open {
            return;
        }
        let theme = self.theme.clone();
        let mut open = self.download_open;
        let mut close_clicked = false;
        let mut url = self.download_url.clone();
        let busy = self.download_busy;
        let status = self.download_status.clone();
        let ytdlp = self.ytdlp_available;
        let ffmpeg = self.ffmpeg_available;
        let dest = download::default_download_dir();
        let mut start = false;
        let mut refresh = false;

        egui::Window::new("Скачать трек по ссылке")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.set_max_width(540.0);
                ui.label(
                    RichText::new(
                        "Вставьте ссылку на YouTube, VK, SoundCloud или другую страницу с треком — yt-dlp вытащит лучший звук. Прямые ссылки на mp3, ogg, flac, wav, mp4 и m4a скачиваются и без yt-dlp.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
                ui.add_space(8.0);
                ui.add_enabled_ui(!busy, |ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut url)
                            .hint_text("https://www.youtube.com/watch?v=…")
                            .desired_width(f32::INFINITY),
                    );
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        start = true;
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Куда: {}", dest.display()))
                            .small()
                            .color(c32(theme.text_muted)),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ytdlp {
                        ui::chip(ui, "yt-dlp готов", &theme);
                        if ffmpeg {
                            ui::chip(ui, "ffmpeg → mp3", &theme);
                        } else {
                            ui::chip(ui, "без ffmpeg (m4a/mp3)", &theme);
                        }
                    } else {
                        ui.label(
                            RichText::new(
                                "yt-dlp ещё не установлен — при первой загрузке по ссылке плеер сам скачает его в ~/.local/share/music-player/bin (нужны curl/wget и python3).",
                            )
                            .small()
                            .color(Color32::from_rgb(0xFF, 0xC8, 0x57)),
                        );
                    }
                    if ui
                        .small_button("Проверить снова")
                        .on_hover_text("Повторно проверить наличие yt-dlp и ffmpeg")
                        .clicked()
                    {
                        refresh = true;
                    }
                });
                if let Some((text, is_error)) = &status {
                    ui.add_space(6.0);
                    let color = if *is_error {
                        ui.visuals().error_fg_color
                    } else if busy {
                        c32(theme.accent)
                    } else {
                        c32(theme.text_muted)
                    };
                    ui.horizontal_wrapped(|ui| {
                        if busy {
                            ui.spinner();
                        }
                        ui.label(RichText::new(text).small().color(color));
                    });
                    if *is_error {
                        ui.label(
                            RichText::new(
                                "Совет: для YouTube/VK нужны curl или wget (yt-dlp плеер скачает сам), а для прямых ссылок — расширение mp3, ogg, flac, wav, mp4 или m4a.",
                            )
                            .small()
                            .color(c32(theme.text_muted)),
                        );
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if ui::primary_button(ui, "Скачать и включить", &theme).clicked() {
                            start = true;
                        }
                    });
                    if busy {
                        ui.spinner();
                        ui.label(RichText::new("Качаю…").small().color(c32(theme.text_muted)));
                    }
                    if ui::ghost_button(ui, "Закрыть", &theme).clicked() {
                        close_clicked = true;
                    }
                });
            });

        if close_clicked {
            open = false;
        }
        self.download_open = open;
        self.download_url = url;
        if refresh {
            self.refresh_download_tools();
        }
        if start && !busy {
            self.download_open = true;
            self.start_download();
        }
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

    // ------------------------------------------------------------------
    // Playback pipeline (all decoding / rendering happens on workers)
    // ------------------------------------------------------------------

    fn start_prepare(
        &mut self,
        kind: PrepKind,
        path: PathBuf,
        position: Option<f64>,
        playing: bool,
    ) {
        self.prep_generation = self.prep_generation.wrapping_add(1);
        self.preparing = true;
        self.prep_kind = kind;
        self.pending_path = Some(path.clone());
        self.pending_position = position;
        self.pending_playing = playing;
        self.pending_effects = self.fx_draft.clone().sanitized();
        workers::spawn_prepare(
            self.prep_tx.clone(),
            self.prep_generation,
            path,
            self.pending_effects.clone(),
        );
    }

    /// Starts playback of a local file and puts it into the queue. Returns
    /// immediately: decoding and effect rendering run in a worker thread.
    pub(crate) fn play_path(&mut self, path: &Path) {
        let idx = self.queue.push(path.to_path_buf());
        self.queue.select(idx);
        self.meta = self
            .metas
            .get(path)
            .cloned()
            .unwrap_or_else(|| TrackMeta::from_path(path));
        self.track_info = None;
        self.player.stop();
        self.start_prepare(PrepKind::NewTrack, path.to_path_buf(), None, true);
    }

    /// Plays the queue item at `index`.
    pub(crate) fn play_index(&mut self, index: usize) {
        if let Some(path) = self.queue.select(index).cloned() {
            self.play_path(&path);
        }
    }

    /// Seeks to an absolute position in seconds. During a background
    /// re-render the target position is remembered for the new audio.
    pub(crate) fn seek_to(&mut self, secs: f64) {
        let secs = secs.max(0.0);
        if self.preparing {
            self.pending_position = Some(secs);
            if self.player.has_track() {
                self.player.seek_to(secs);
            }
        } else {
            self.player.seek_to(secs);
        }
    }

    pub(crate) fn toggle_play(&mut self) {
        if self.preparing {
            if self.player.has_track() {
                self.player.toggle_pause();
            }
            self.pending_playing = !self.pending_playing;
            return;
        }
        if self.player.has_track() {
            self.player.toggle_pause();
        } else if !self.queue.is_empty() {
            let index = self.queue.current_index().unwrap_or(0);
            self.play_index(index);
        }
    }

    fn advance(&mut self, wrap: bool) -> bool {
        let selected =
            self.queue.next_track().is_some() || (wrap && self.queue.select(0).is_some());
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
        if !self.preparing && self.player.position() > 3.0 {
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
        self.prep_generation = self.prep_generation.wrapping_add(1);
        self.preparing = false;
        self.pending_path = None;
        self.pending_position = None;
        self.pending_playing = false;
        self.player.stop();
        self.track_info = None;
        self.meta = TrackMeta::default();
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
            self.notify("Эти файлы уже есть в плейлисте");
        } else {
            self.notify(format!("Добавлено в плейлист: {added}"));
        }
    }

    pub(crate) fn remove_queue_item(&mut self, index: usize) {
        let removed = self.queue.tracks().get(index).cloned();
        let Some(removed) = removed else { return };
        self.queue.remove(index);
        let is_current = self.pending_path.as_deref() == Some(removed.as_path())
            || self.player.current_path() == Some(removed.as_path());
        if is_current {
            self.stop_playback();
        }
    }

    pub(crate) fn clear_queue(&mut self) {
        self.queue.clear();
        self.stop_playback();
    }

    /// Shuffles the playlist, keeping the current track selected.
    pub(crate) fn shuffle_queue(&mut self) {
        self.queue.shuffle();
        self.notify("Плейлист перемешан");
    }

    /// Replaces the intended effects. If a track is loaded (or loading), the
    /// track is re-rendered on a worker thread keeping position and pause state.
    pub(crate) fn update_effects(&mut self, fx: Effects) {
        let fx = fx.sanitized();
        self.fx_draft = fx.clone();
        let target = if self.preparing {
            self.pending_path.clone()
        } else {
            self.player.current_path().map(Path::to_path_buf)
        };
        let Some(path) = target else {
            self.pending_effects = fx;
            return;
        };
        if self.preparing {
            if self.pending_effects == fx {
                return;
            }
        } else if *self.player.effects() == fx {
            return;
        }
        let position = if self.preparing {
            self.pending_position
        } else {
            Some(self.player.position())
        };
        let playing = if self.preparing {
            self.pending_playing
        } else {
            self.player.is_playing()
        };
        let kind = if self.preparing {
            self.prep_kind
        } else {
            PrepKind::ReRender
        };
        self.start_prepare(kind, path, position, playing);
    }

    fn poll_workers(&mut self) {
        while let Ok(msg) = self.prep_rx.try_recv() {
            if msg.generation != self.prep_generation {
                continue;
            }
            self.preparing = false;
            let kind = self.prep_kind;
            match msg.result {
                Ok(prepared) => {
                    let position = self.pending_position.take();
                    let playing = self.pending_playing;
                    let info = prepared.info.clone();
                    match self.player.play_prepared(prepared, position, playing) {
                        Ok(()) => {
                            self.meta = self
                                .metas
                                .get(&info.path)
                                .cloned()
                                .unwrap_or_else(|| TrackMeta::from_path(&info.path));
                            self.pending_path = Some(info.path.clone());
                            self.durations.insert(info.path.clone(), info.duration_secs);
                            self.track_info = Some(info);
                        }
                        Err(error) => {
                            self.notify_error(error.to_string());
                            self.pending_path = None;
                            self.pending_playing = false;
                            self.player.stop();
                            self.track_info = None;
                        }
                    }
                }
                Err(error) => {
                    self.notify_error(error);
                    if kind == PrepKind::NewTrack {
                        self.pending_path = None;
                        self.pending_playing = false;
                        self.player.stop();
                        self.track_info = None;
                    } else {
                        // Re-render failed: roll the draft back so the effects
                        // tab does not retry the same failing render forever.
                        self.fx_draft = self.player.effects().clone();
                        self.pending_effects = self.fx_draft.clone();
                    }
                }
            }
        }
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
                OverlayAction::Seek(secs) => self.seek_to(secs),
                OverlayAction::Close => self.overlay_config.visible = false,
            }
        }
    }

    fn sync_overlay(&mut self, ctx: &Context) {
        self.overlay_shared.set_theme(self.theme.clone());
        self.overlay_shared.set_config(self.overlay_config.clone());

        let track = self.display_track();
        let meta = if self.has_track() && !self.meta.title.is_empty() {
            self.meta.clone()
        } else {
            track
                .as_deref()
                .map(|path| {
                    self.metas
                        .get(path)
                        .cloned()
                        .unwrap_or_else(|| TrackMeta::from_path(path))
                })
                .unwrap_or_default()
        };
        let cover_path = track.as_deref().and_then(|p| self.cover_for_track(p));
        let cover_key = cover_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        if self.overlay_cover_key.as_ref() != Some(&cover_key) {
            self.overlay_cover_key = Some(cover_key.clone());
            let texture = cover_path.as_deref().and_then(|path| {
                cover::load_rgba_bounded(path, 512)
                    .ok()
                    .map(|(size, rgba)| {
                        let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                        ctx.load_texture("overlay-cover", image, egui::TextureOptions::LINEAR)
                    })
            });
            self.overlay_shared.set_cover(cover_key, texture);
        }

        let model = OverlayModel {
            title: meta.title.clone(),
            artist: meta.artist.clone(),
            position: if self.has_track() {
                self.display_position()
            } else {
                0.0
            },
            duration: self.display_duration(),
            playing: self.is_playing(),
            has_track: self.has_track() || track.is_some(),
            volume: self.player.volume(),
            muted: self.player.is_muted(),
        };
        self.overlay_shared.set_model(model);
        mp_overlay::show(ctx, &self.overlay_shared, &self.overlay_tx);
    }

    fn poll_playback(&mut self) {
        if !self.preparing && self.player.has_track() && self.player.track_ended() {
            if self.repeat {
                if let Some(path) = self.current_track() {
                    self.play_path(&path);
                }
                return;
            }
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
        if self.player.has_track() && !self.preparing {
            if left {
                self.player.seek_by(-5.0);
            }
            if right {
                self.player.seek_by(5.0);
            }
        }
    }

    /// Drops of audio files and images onto the window.
    fn poll_dropped_files(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let mut audio = Vec::new();
        for path in dropped {
            if mp_audio::is_supported_audio(&path) {
                audio.push(path);
            } else if path.is_dir() {
                audio.extend(crate::browser::collect_audio_recursive(&path));
            } else if cover::is_supported_image(&path) {
                if self.tab == Tab::Themes || !self.has_track() {
                    self.set_background_image(path);
                    self.notify("Фон окна обновлён");
                } else {
                    self.set_cover_path(path);
                }
            }
        }
        if !audio.is_empty() {
            let first = audio.first().cloned();
            let had_track = self.has_track();
            self.add_files(audio);
            if !had_track {
                if let Some(path) = first {
                    self.play_path(&path);
                }
            }
        }
    }

    /// Smooth vinyl spin-up / spin-down animation.
    fn animate_vinyl(&mut self, ctx: &Context) {
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.1);
        let target = if self.is_playing() {
            std::f32::consts::TAU / 1.8
        } else {
            0.0
        };
        let k = (dt
            * if target > self.vinyl_velocity {
                3.2
            } else {
                2.0
            })
        .min(1.0);
        self.vinyl_velocity += (target - self.vinyl_velocity) * k;
        if target == 0.0 && self.vinyl_velocity.abs() < 0.02 {
            self.vinyl_velocity = 0.0;
        }
        self.vinyl_angle = (self.vinyl_angle + self.vinyl_velocity * dt) % std::f32::consts::TAU;
    }

    // ------------------------------------------------------------------
    // Chrome: navigation rail, playlist, mini player, notifications
    // ------------------------------------------------------------------

    fn rail(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), 20.0, c32a(theme.accent, 0.18));
            ui.painter().circle_stroke(
                rect.center(),
                19.5,
                Stroke::new(1.0_f32, c32a(theme.accent, 0.55)),
            );
            ui::paint_icon(
                ui.painter(),
                rect.shrink(10.0),
                Icon::Music,
                c32(theme.accent),
            );
            ui.add_space(14.0);
        });
        for tab in Tab::ALL {
            let resp = ui::rail_button(ui, tab.icon(), tab.label(), self.tab == tab, &theme);
            if resp.clicked() {
                self.set_tab(tab);
            }
            ui.add_space(4.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.add_space(4.0);
            let resp = ui::rail_button(
                ui,
                Icon::Overlay,
                "Оверлей",
                self.overlay_config.visible,
                &theme,
            )
            .on_hover_text(
                "Компактная капсула сверху по центру поверх всех окон: сквозные клики, непрозрачность, перемотка и управление воспроизведением.",
            );
            if resp.clicked() {
                self.overlay_config.visible = !self.overlay_config.visible;
            }
            ui.add_space(4.0);
        });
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
                Color32::from_rgb(0x4A, 0x16, 0x22),
                Color32::from_rgb(0xFF, 0x6B, 0x81),
                Color32::from_rgb(0xFF, 0xE4, 0xE8),
            )
        } else {
            (c32(theme.panel_bg), c32(theme.accent), c32(theme.text))
        };
        egui::Area::new(Id::new("notice"))
            .anchor(Align2::RIGHT_BOTTOM, [-84.0, -102.0])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0_f32, stroke))
                    .corner_radius(12.0)
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        let chars = text.chars().count() as f32;
                        ui.set_min_width((chars * 7.4 + 6.0).min(520.0));
                        ui.set_max_width(540.0);
                        let wrap = if chars > 66.0 {
                            egui::TextWrapMode::Wrap
                        } else {
                            egui::TextWrapMode::Extend
                        };
                        ui.add(
                            egui::Label::new(RichText::new(text).color(text_color)).wrap_mode(wrap),
                        );
                    });
            });
        ctx.request_repaint_after(remaining.min(Duration::from_millis(250)));
    }
}

impl eframe::App for MusicPlayerApp {
    /// Clear both viewports to transparent so the frameless overlay card has
    /// clean rounded corners instead of an opaque rectangle around it. The
    /// main window paints its own full-screen background every frame.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Color32::TRANSPARENT.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_workers();
        self.poll_downloads();
        self.poll_overlay();
        self.poll_playback();
        self.handle_shortcuts(ctx);
        self.poll_dropped_files(ctx);
        self.animate_vinyl(ctx);

        if self.applied_theme.as_ref() != Some(&self.theme) {
            theme_ext::apply_theme(ctx, &self.theme);
            self.applied_theme = Some(self.theme.clone());
        }
        let theme = self.theme.clone();
        let screen = ctx.screen_rect();
        self.bg_renderer
            .paint(ctx, screen, &theme, &self.background);
        let weather_active =
            weather::paint(ctx, screen, &theme, self.weather, self.weather_intensity);

        let panel_frame = |alpha: f32| ui::panel_frame(&theme, alpha);

        egui::SidePanel::right("rail")
            .exact_width(66.0)
            .resizable(false)
            .frame(panel_frame(0.55).inner_margin(Margin::symmetric(7, 12)))
            .show(ctx, |ui| self.rail(ui));

        egui::SidePanel::left("playlist")
            .exact_width(300.0)
            .resizable(false)
            .frame(panel_frame(0.62).inner_margin(Margin::same(0)))
            .show(ctx, |ui| ui::player::playlist(self, ui));

        egui::TopBottomPanel::bottom("mini-player")
            .frame(panel_frame(0.78).inner_margin(Margin::symmetric(16, 8)))
            .show(ctx, |ui| ui::player::mini_bar(self, ui));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| {
                let (opacity, offset) = self.tab_animation();
                let rect = ui
                    .available_rect_before_wrap()
                    .translate(egui::vec2(0.0, offset));
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    ui.multiply_opacity(opacity);
                    match self.tab {
                        Tab::Player => ui::player::show(self, ui),
                        Tab::Effects => ui::effects::show(self, ui),
                        Tab::Themes => ui::themes::show(self, ui),
                        Tab::Settings => ui::settings::show(self, ui),
                    }
                });
            });

        self.browser_window(ctx);
        self.download_window(ctx);
        self.image_picker_window(ctx);
        self.notice_ui(ctx);
        self.sync_overlay(ctx);
        self.autosave_settings();

        if weather_active {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if self.is_playing() || self.vinyl_velocity.abs() > 0.01 || self.tab_animating() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let mut snapshot = self.collect_settings();
        snapshot.sanitize();
        let _ = snapshot.save();
    }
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

    #[test]
    fn tabs_expose_unique_labels() {
        let mut labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), Tab::ALL.len());
    }
}
