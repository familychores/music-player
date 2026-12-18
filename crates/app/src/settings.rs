//! Settings persisted in the XDG config directory (`config.toml`).

use std::collections::HashMap;
use std::path::PathBuf;

use directories::ProjectDirs;
use mp_audio::Effects;
use mp_theme::{Background, BuiltinTheme, Theme};

use crate::weather::Weather;
use serde::{Deserialize, Serialize};

/// All persistent user settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Built-in theme id (`cosmos`, `aurora`, …) or `custom`.
    pub theme_id: String,
    /// Custom theme TOML when `theme_id == "custom"`.
    pub custom_theme: Option<String>,
    /// Contents of the TOML editor (restored between sessions).
    pub theme_toml: String,
    /// Window background (theme default, gradient, or PNG/JPEG/GIF image).
    pub background: Background,
    /// Player volume, `0.0..=1.0`.
    pub volume: f32,
    pub muted: bool,
    /// Output device name (`None` = system default).
    pub device: Option<String>,
    /// Audio effects (gain, bass boost, speed, reverb, echo, 8D).
    pub effects: Effects,
    /// Repeat the current track when it ends.
    pub repeat: bool,
    /// Playlist queue (paths that still exist are restored).
    pub queue: Vec<PathBuf>,
    /// Last selected track in the queue.
    pub last_track: Option<PathBuf>,
    /// Manually chosen cover images per track (`track path -> image path`).
    pub covers: HashMap<String, PathBuf>,
    pub overlay_click_through: bool,
    pub overlay_opacity: f32,
    /// Procedural weather over the window background.
    pub weather: Weather,
    /// Weather density, `0.1..=1.0`.
    pub weather_intensity: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_id: BuiltinTheme::Dark.id().to_string(),
            custom_theme: None,
            theme_toml: String::new(),
            background: Background::default(),
            volume: 0.8,
            muted: false,
            device: None,
            effects: Effects::default(),
            repeat: false,
            queue: Vec::new(),
            last_track: None,
            covers: HashMap::new(),
            overlay_click_through: false,
            overlay_opacity: 0.92,
            weather: Weather::Off,
            weather_intensity: 0.6,
        }
    }
}

/// Path of the config file (`$XDG_CONFIG_HOME/music-player/config.toml`).
pub fn config_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "MusicPlayer", "music-player")
        .map(|d| d.config_dir().join("config.toml"))
}

impl Settings {
    /// Loads the settings. Missing file → defaults; broken file → defaults +
    /// an error message (never panics).
    pub fn load() -> (Self, Option<String>) {
        let Some(path) = config_path() else {
            return (
                Self::default(),
                Some("Не удалось определить каталог настроек (XDG)".to_string()),
            );
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Settings>(&text) {
                Ok(mut settings) => {
                    settings.sanitize();
                    (settings, None)
                }
                Err(error) => (
                    Self::default(),
                    Some(format!(
                        "Настройки повреждены ({}): {error}",
                        path.display()
                    )),
                ),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(error) => (
                Self::default(),
                Some(format!("Не удалось прочитать {}: {error}", path.display())),
            ),
        }
    }

    /// Saves the settings atomically (write temp file, then rename).
    pub fn save(&self) -> Result<(), String> {
        let path = config_path()
            .ok_or_else(|| "Не удалось определить каталог настроек (XDG)".to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let text =
            toml::to_string_pretty(self).map_err(|e| format!("сериализация настроек: {e}"))?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(())
    }

    /// Clamps numeric values into valid ranges.
    pub fn sanitize(&mut self) {
        if !self.volume.is_finite() {
            self.volume = 0.8;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
        if !self.overlay_opacity.is_finite() {
            self.overlay_opacity = 0.92;
        }
        self.overlay_opacity = self.overlay_opacity.clamp(0.3, 1.0);
        if !self.weather_intensity.is_finite() {
            self.weather_intensity = 0.6;
        }
        self.weather_intensity = self.weather_intensity.clamp(0.1, 1.0);
        self.effects = self.effects.clone().sanitized();
        if let Background::Image { dim, blur, .. } = &mut self.background {
            *dim = if dim.is_finite() {
                dim.clamp(0.0, 1.0)
            } else {
                0.0
            };
            *blur = if blur.is_finite() {
                blur.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        if let Background::Gradient { angle_deg, .. } = &mut self.background {
            *angle_deg = if angle_deg.is_finite() {
                angle_deg.rem_euclid(360.0)
            } else {
                90.0
            };
        }
        if let Background::Blur { radius, .. } = &mut self.background {
            *radius = if radius.is_finite() {
                radius.clamp(40.0, 400.0)
            } else {
                150.0
            };
        }
        self.covers
            .retain(|track, cover| !track.is_empty() && !cover.as_os_str().is_empty());
    }
}

/// Resolves a theme id (+ optional custom TOML) into a theme; falls back to Dark.
pub fn theme_from_id(id: &str, custom_toml: Option<&str>) -> Theme {
    if id == "custom" {
        if let Some(text) = custom_toml {
            if let Ok(theme) = Theme::from_toml(text) {
                return theme.sanitized();
            }
        }
    }
    BuiltinTheme::ALL
        .iter()
        .find(|b| b.id() == id)
        .map(|b| b.theme())
        .unwrap_or_else(|| BuiltinTheme::Dark.theme())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_toml_roundtrip() {
        let base_effects = Effects {
            bass_boost: true,
            speed: mp_audio::SpeedMode::Nightcore,
            ..Effects::default()
        };
        let s = Settings {
            volume: 0.42,
            effects: base_effects,
            theme_id: "sakura".into(),
            repeat: true,
            background: Background::Gradient {
                from: mp_theme::Rgba::rgb(1, 2, 3),
                to: mp_theme::Rgba::rgb(4, 5, 6),
                angle_deg: 45.0,
            },
            queue: vec![PathBuf::from("/music/a.mp3")],
            covers: HashMap::from([("/music/a.mp3".to_string(), PathBuf::from("/music/a.jpg"))]),
            weather: Weather::Snow,
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn sanitize_clamps_values() {
        let effects = Effects {
            gain: f32::NAN,
            ..Effects::default()
        };
        let mut s = Settings {
            volume: 9.0,
            overlay_opacity: 0.01,
            effects,
            covers: HashMap::from([
                ("/a.mp3".to_string(), PathBuf::from("/a.jpg")),
                ("/b.mp3".to_string(), PathBuf::new()),
            ]),
            ..Settings::default()
        };
        s.sanitize();
        assert_eq!(s.volume, 1.0);
        assert_eq!(s.overlay_opacity, 0.3);
        assert_eq!(s.effects.gain, 1.0);
        assert_eq!(s.covers.len(), 1);
    }

    #[test]
    fn unknown_ids_fall_back_to_dark() {
        let t = theme_from_id("does-not-exist", None);
        assert_eq!(t.name, BuiltinTheme::Dark.theme().name);
        let t = theme_from_id("custom", Some("not toml ["));
        assert_eq!(t.name, BuiltinTheme::Dark.theme().name);
        let custom = BuiltinTheme::Pearl.theme().to_toml().unwrap();
        let t = theme_from_id("custom", Some(&custom));
        assert_eq!(t.name, BuiltinTheme::Pearl.theme().name);
    }

    #[test]
    fn default_theme_id_is_valid() {
        let s = Settings::default();
        assert_eq!(theme_from_id(&s.theme_id, None), BuiltinTheme::Dark.theme());
    }
}
