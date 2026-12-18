//! Theme description, built-in minimalist themes and TOML (de)serialization.

use serde::{Deserialize, Serialize};

use crate::{Rgba, ThemeError};

/// Overlay decoration effects attached to a theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayEffects {
    /// Soft outer glow around the overlay card.
    pub glow: bool,
    /// Frosted/blurred translucent card background.
    pub blur: bool,
    /// Bright double outline in the accent color.
    pub neon: bool,
    /// Retro pixel-art frame in the corners.
    pub pixel_frame: bool,
}

/// Complete visual theme. All colors are straight RGBA, the UI derives every
/// widget state from these few colors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// Human readable theme name.
    pub name: String,
    /// Main window background (top color for gradients).
    pub window_bg: Rgba,
    /// Secondary background (bottom color of the default gradient).
    pub window_bg_alt: Rgba,
    /// Background of cards, playlists and the overlay.
    pub panel_bg: Rgba,
    /// Primary text.
    pub text: Rgba,
    /// Secondary / muted text.
    pub text_muted: Rgba,
    /// Accent color for active elements, progress and highlights.
    pub accent: Rgba,
    /// Text drawn on top of the accent color.
    pub on_accent: Rgba,
    /// Idle widget background.
    pub widget_bg: Rgba,
    /// Hovered widget background.
    pub widget_hover: Rgba,
    /// Borders and separators.
    pub border: Rgba,
    /// Selected item highlight background.
    pub selection: Rgba,
    /// Unfilled part of progress bars.
    pub progress_track: Rgba,
    /// Corner radius in points.
    pub radius: f32,
    /// Window opacity, `0.3..=1.0`.
    pub opacity: f32,
    /// Overlay decoration effects.
    pub overlay: OverlayEffects,
}

impl Default for Theme {
    fn default() -> Self {
        BuiltinTheme::Dark.theme()
    }
}

/// Built-in themes (drawn by code; the `Pig` theme also ships a photo background).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltinTheme {
    Cosmos,
    Aurora,
    Sakura,
    Ocean,
    Sunset,
    Neon,
    Pearl,
    VietnamPig,
    Dark,
}

impl BuiltinTheme {
    pub const ALL: [BuiltinTheme; 9] = [
        BuiltinTheme::Dark,
        BuiltinTheme::Cosmos,
        BuiltinTheme::Aurora,
        BuiltinTheme::Sakura,
        BuiltinTheme::Ocean,
        BuiltinTheme::Sunset,
        BuiltinTheme::Neon,
        BuiltinTheme::Pearl,
        BuiltinTheme::VietnamPig,
    ];

    /// Display name (Russian UI).
    pub fn label(self) -> &'static str {
        match self {
            Self::Cosmos => "Космос",
            Self::Aurora => "Аврора",
            Self::Sakura => "Сакура",
            Self::Ocean => "Океан",
            Self::Sunset => "Закат",
            Self::Neon => "Неон",
            Self::Pearl => "Жемчуг",
            Self::VietnamPig => "Вьетнамская свинка",
            Self::Dark => "Тёмная",
        }
    }

    /// Stable identifier used in configs.
    pub fn id(self) -> &'static str {
        match self {
            Self::Cosmos => "cosmos",
            Self::Aurora => "aurora",
            Self::Sakura => "sakura",
            Self::Ocean => "ocean",
            Self::Sunset => "sunset",
            Self::Neon => "neon",
            Self::Pearl => "pearl",
            Self::VietnamPig => "vietnam-pig",
            Self::Dark => "dark",
        }
    }

    /// Whether the theme has a bundled photo background.
    pub fn has_artwork(self) -> bool {
        matches!(self, Self::VietnamPig)
    }

    /// Whether the theme has a light background (affects procedural details).
    pub fn is_light(self) -> bool {
        matches!(self, Self::Pearl)
    }

    /// Builds the theme.
    #[allow(clippy::too_many_lines)]
    pub fn theme(self) -> Theme {
        let c = Rgba::rgb;
        match self {
            Self::Cosmos => Theme {
                name: "Космос".into(),
                window_bg: c(0x07, 0x05, 0x10),
                window_bg_alt: c(0x1B, 0x0B, 0x3A),
                panel_bg: c(0x14, 0x0D, 0x2B),
                text: c(0xF0, 0xEB, 0xFF),
                text_muted: c(0xA7, 0x9B, 0xC9),
                accent: c(0xC0, 0x84, 0xFC),
                on_accent: c(0x16, 0x08, 0x26),
                widget_bg: c(0x1E, 0x14, 0x40),
                widget_hover: c(0x2B, 0x1D, 0x58),
                border: c(0x3B, 0x2A, 0x6B),
                selection: c(0x7C, 0x3A, 0xED),
                progress_track: c(0x24, 0x1A, 0x45),
                radius: 18.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: true,
                    pixel_frame: false,
                },
            },
            Self::Aurora => Theme {
                name: "Аврора".into(),
                window_bg: c(0x04, 0x12, 0x1A),
                window_bg_alt: c(0x0B, 0x2B, 0x2E),
                panel_bg: c(0x0A, 0x1F, 0x26),
                text: c(0xE6, 0xFF, 0xF8),
                text_muted: c(0x8F, 0xBD, 0xB5),
                accent: c(0x4D, 0xFF, 0xC3),
                on_accent: c(0x03, 0x20, 0x19),
                widget_bg: c(0x0F, 0x2C, 0x33),
                widget_hover: c(0x15, 0x40, 0x4A),
                border: c(0x1E, 0x5A, 0x5C),
                selection: c(0x1F, 0xA8, 0x8A),
                progress_track: c(0x11, 0x30, 0x38),
                radius: 18.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Sakura => Theme {
                name: "Сакура".into(),
                window_bg: c(0x17, 0x0A, 0x16),
                window_bg_alt: c(0x3A, 0x14, 0x30),
                panel_bg: c(0x24, 0x12, 0x26),
                text: c(0xFF, 0xEF, 0xF7),
                text_muted: c(0xC7, 0x9B, 0xB8),
                accent: c(0xFF, 0x8F, 0xBF),
                on_accent: c(0x2A, 0x0A, 0x1A),
                widget_bg: c(0x33, 0x1A, 0x33),
                widget_hover: c(0x48, 0x25, 0x48),
                border: c(0x5C, 0x2F, 0x54),
                selection: c(0xB9, 0x4A, 0x82),
                progress_track: c(0x33, 0x1A, 0x33),
                radius: 18.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Ocean => Theme {
                name: "Океан".into(),
                window_bg: c(0x03, 0x11, 0x1F),
                window_bg_alt: c(0x0A, 0x2A, 0x4A),
                panel_bg: c(0x08, 0x1C, 0x33),
                text: c(0xEA, 0xF5, 0xFF),
                text_muted: c(0x8F, 0xB0, 0xCE),
                accent: c(0x4D, 0xC3, 0xFF),
                on_accent: c(0x04, 0x1A, 0x2B),
                widget_bg: c(0x0D, 0x28, 0x42),
                widget_hover: c(0x14, 0x3A, 0x5E),
                border: c(0x1C, 0x4B, 0x75),
                selection: c(0x1F, 0x7F, 0xBF),
                progress_track: c(0x0D, 0x28, 0x42),
                radius: 18.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Sunset => Theme {
                name: "Закат".into(),
                window_bg: c(0x18, 0x0A, 0x12),
                window_bg_alt: c(0x3F, 0x16, 0x26),
                panel_bg: c(0x26, 0x10, 0x1E),
                text: c(0xFF, 0xF0, 0xE8),
                text_muted: c(0xCF, 0xA0, 0x91),
                accent: c(0xFF, 0x9A, 0x62),
                on_accent: c(0x2B, 0x0F, 0x08),
                widget_bg: c(0x36, 0x17, 0x2A),
                widget_hover: c(0x4C, 0x20, 0x38),
                border: c(0x63, 0x30, 0x4A),
                selection: c(0xC7, 0x54, 0x3A),
                progress_track: c(0x36, 0x17, 0x2A),
                radius: 18.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Neon => Theme {
                name: "Неон".into(),
                window_bg: c(0x06, 0x06, 0x0F),
                window_bg_alt: c(0x12, 0x10, 0x2B),
                panel_bg: c(0x0E, 0x0C, 0x22),
                text: c(0xF2, 0xF0, 0xFF),
                text_muted: c(0x9C, 0x97, 0xC9),
                accent: c(0x00, 0xE5, 0xFF),
                on_accent: c(0x00, 0x1A, 0x1F),
                widget_bg: c(0x17, 0x14, 0x33),
                widget_hover: c(0x21, 0x1C, 0x49),
                border: c(0x36, 0x30, 0x7A),
                selection: c(0xFF, 0x3F, 0xD8),
                progress_track: c(0x17, 0x14, 0x33),
                radius: 16.0,
                opacity: 0.97,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: true,
                    pixel_frame: false,
                },
            },
            Self::Pearl => Theme {
                name: "Жемчуг".into(),
                window_bg: c(0xF5, 0xF3, 0xFB),
                window_bg_alt: c(0xE6, 0xE1, 0xF4),
                panel_bg: c(0xFD, 0xFC, 0xFF),
                text: c(0x22, 0x1C, 0x33),
                text_muted: c(0x6F, 0x68, 0x87),
                accent: c(0x6C, 0x4D, 0xFF),
                on_accent: c(0xFF, 0xFF, 0xFF),
                widget_bg: c(0xF1, 0xEE, 0xFA),
                widget_hover: c(0xE4, 0xDE, 0xFA),
                border: c(0xD5, 0xCD, 0xEB),
                selection: c(0xCF, 0xC2, 0xFF),
                progress_track: c(0xDD, 0xD5, 0xF0),
                radius: 18.0,
                opacity: 0.97,
                overlay: OverlayEffects {
                    glow: false,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::VietnamPig => Theme {
                name: "Вьетнамская свинка".into(),
                window_bg: c(0x05, 0x05, 0x06),
                window_bg_alt: c(0x18, 0x18, 0x1A),
                panel_bg: c(0x0D, 0x0D, 0x0F),
                text: c(0xF5, 0xF5, 0xF7),
                text_muted: c(0xA3, 0xA3, 0xAB),
                accent: c(0xF2, 0xB8, 0xC6),
                on_accent: c(0x1A, 0x10, 0x14),
                widget_bg: c(0x1A, 0x1A, 0x1E),
                widget_hover: c(0x28, 0x28, 0x2E),
                border: c(0x3A, 0x3A, 0x42),
                selection: c(0x4A, 0x36, 0x3E),
                progress_track: c(0x22, 0x22, 0x27),
                radius: 18.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Dark => Theme {
                name: "Тёмная".into(),
                window_bg: c(0x1E, 0x1F, 0x22),
                window_bg_alt: c(0x23, 0x24, 0x28),
                panel_bg: c(0x2B, 0x2D, 0x31),
                text: c(0xF2, 0xF3, 0xF5),
                text_muted: c(0xB5, 0xBA, 0xC1),
                accent: c(0xE6, 0xE8, 0xEB),
                on_accent: c(0x17, 0x18, 0x1A),
                widget_bg: c(0x31, 0x33, 0x38),
                widget_hover: c(0x3C, 0x3F, 0x45),
                border: c(0x45, 0x48, 0x4F),
                selection: c(0x3B, 0x3D, 0x44),
                progress_track: c(0x3A, 0x3C, 0x42),
                radius: 12.0,
                opacity: 1.0,
                overlay: OverlayEffects {
                    glow: false,
                    blur: false,
                    neon: false,
                    pixel_frame: false,
                },
            },
        }
    }
}

impl Theme {
    /// Clamps `radius` and `opacity` (and the background-independent numeric fields)
    /// to sane ranges. Returns the corrected theme.
    pub fn sanitized(mut self) -> Self {
        self.radius = if self.radius.is_finite() {
            self.radius.clamp(0.0, 24.0)
        } else {
            8.0
        };
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(0.3, 1.0)
        } else {
            1.0
        };
        if self.name.trim().is_empty() {
            self.name = "Своя тема".into();
        }
        self
    }

    /// Serializes the theme to pretty TOML.
    pub fn to_toml(&self) -> Result<String, ThemeError> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Parses a theme from TOML. Missing fields fall back to the default theme,
    /// so old or partial files keep loading.
    pub fn from_toml(input: &str) -> Result<Self, ThemeError> {
        let theme: Theme = toml::from_str(input)?;
        Ok(theme.sanitized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_roundtrip_through_toml() {
        for b in BuiltinTheme::ALL {
            let theme = b.theme();
            let text = theme.to_toml().unwrap();
            let back = Theme::from_toml(&text).unwrap();
            assert_eq!(theme, back, "theme {} did not roundtrip", b.label());
            assert_eq!(theme.name, b.label());
        }
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let theme =
            Theme::from_toml("name = \"OnlyName\"\nopacity = 9.0\nradius = -3.0\n").unwrap();
        assert_eq!(theme.name, "OnlyName");
        assert_eq!(theme.opacity, 1.0);
        assert_eq!(theme.radius, 0.0);
        assert_eq!(theme.accent, Theme::default().accent);
    }

    #[test]
    fn broken_color_is_an_error() {
        let err = Theme::from_toml("accent = \"not-a-color\"").unwrap_err();
        assert!(err.to_string().contains("invalid color"), "{err}");
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = BuiltinTheme::ALL.iter().map(|b| b.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), BuiltinTheme::ALL.len());
    }

    #[test]
    fn default_theme_is_dark() {
        assert_eq!(Theme::default(), BuiltinTheme::Dark.theme());
    }
}
