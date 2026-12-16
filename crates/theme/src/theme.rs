//! Theme description, built-in themes and TOML (de)serialization.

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
    /// Selected item / lyric highlight background.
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
        BuiltinTheme::Night.theme()
    }
}

/// Names of the themes that are built into the binary (drawn purely by code).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltinTheme {
    Console,
    WindowsXp,
    MyLittlePony,
    Night,
    Space,
    Cherry,
    MinimalLight,
}

impl BuiltinTheme {
    pub const ALL: [BuiltinTheme; 7] = [
        BuiltinTheme::Console,
        BuiltinTheme::WindowsXp,
        BuiltinTheme::MyLittlePony,
        BuiltinTheme::Night,
        BuiltinTheme::Space,
        BuiltinTheme::Cherry,
        BuiltinTheme::MinimalLight,
    ];

    /// Display name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Console => "Console",
            Self::WindowsXp => "Windows XP",
            Self::MyLittlePony => "My Little Pony",
            Self::Night => "Night",
            Self::Space => "Space",
            Self::Cherry => "Cherry",
            Self::MinimalLight => "Minimal Light",
        }
    }

    /// Stable identifier used in configs.
    pub fn id(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::WindowsXp => "windows-xp",
            Self::MyLittlePony => "my-little-pony",
            Self::Night => "night",
            Self::Space => "space",
            Self::Cherry => "cherry",
            Self::MinimalLight => "minimal-light",
        }
    }

    /// Builds the theme.
    #[allow(clippy::too_many_lines)]
    pub fn theme(self) -> Theme {
        let c = Rgba::rgb;
        match self {
            Self::Console => Theme {
                name: "Console".into(),
                window_bg: c(0x05, 0x08, 0x05),
                window_bg_alt: c(0x0A, 0x14, 0x0A),
                panel_bg: c(0x0C, 0x12, 0x0C),
                text: c(0x33, 0xFF, 0x66),
                text_muted: c(0x1F, 0x9E, 0x44),
                accent: c(0x33, 0xFF, 0x66),
                on_accent: c(0x04, 0x14, 0x0A),
                widget_bg: c(0x12, 0x20, 0x12),
                widget_hover: c(0x1A, 0x33, 0x20),
                border: c(0x1F, 0x7A, 0x3A),
                selection: c(0x33, 0xFF, 0x66),
                progress_track: c(0x16, 0x30, 0x1C),
                radius: 2.0,
                opacity: 0.96,
                overlay: OverlayEffects {
                    glow: true,
                    blur: false,
                    neon: true,
                    pixel_frame: true,
                },
            },
            Self::WindowsXp => Theme {
                name: "Windows XP".into(),
                window_bg: c(0x3A, 0x8B, 0xEA),
                window_bg_alt: c(0x24, 0x5E, 0xDB),
                panel_bg: c(0xEC, 0xE9, 0xD8),
                text: c(0x1A, 0x1A, 0x1A),
                text_muted: c(0x5A, 0x5A, 0x5A),
                accent: c(0x3C, 0x9B, 0x1F),
                on_accent: c(0xFF, 0xFF, 0xFF),
                widget_bg: c(0xFF, 0xFF, 0xFF),
                widget_hover: c(0xD6, 0xE8, 0xFF),
                border: c(0x0B, 0x3D, 0xA8),
                selection: c(0xFF, 0xB0, 0x00),
                progress_track: c(0xC9, 0xC2, 0xB0),
                radius: 6.0,
                opacity: 1.0,
                overlay: OverlayEffects {
                    glow: false,
                    blur: false,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::MyLittlePony => Theme {
                name: "My Little Pony".into(),
                window_bg: c(0xFF, 0xB6, 0xD9),
                window_bg_alt: c(0xC9, 0xA7, 0xFF),
                panel_bg: c(0xFF, 0xF0, 0xF7),
                text: c(0x5B, 0x2A, 0x6B),
                text_muted: c(0x9B, 0x6B, 0xA8),
                accent: c(0xFF, 0x6F, 0xAE),
                on_accent: c(0xFF, 0xFF, 0xFF),
                widget_bg: c(0xFF, 0xE3, 0xF1),
                widget_hover: c(0xFF, 0xFF, 0xFF),
                border: c(0xF4, 0x8F, 0xC4),
                selection: c(0xB3, 0x88, 0xEB),
                progress_track: c(0xF6, 0xC9, 0xE0),
                radius: 16.0,
                opacity: 0.97,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Night => Theme {
                name: "Night".into(),
                window_bg: c(0x0E, 0x10, 0x18),
                window_bg_alt: c(0x17, 0x1B, 0x2B),
                panel_bg: c(0x12, 0x14, 0x1F),
                text: c(0xE8, 0xEA, 0xF6),
                text_muted: c(0x8A, 0x90, 0xB8),
                accent: c(0x7C, 0x8C, 0xFF),
                on_accent: c(0x0B, 0x0D, 0x17),
                widget_bg: c(0x1D, 0x21, 0x36),
                widget_hover: c(0x2A, 0x30, 0x50),
                border: c(0x2A, 0x30, 0x50),
                selection: c(0xA5, 0xB0, 0xFF),
                progress_track: c(0x1D, 0x21, 0x36),
                radius: 10.0,
                opacity: 0.98,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: false,
                    pixel_frame: false,
                },
            },
            Self::Space => Theme {
                name: "Space".into(),
                window_bg: c(0x06, 0x03, 0x0F),
                window_bg_alt: c(0x1B, 0x0B, 0x3A),
                panel_bg: c(0x12, 0x0A, 0x26),
                text: c(0xEA, 0xE6, 0xFF),
                text_muted: c(0x9A, 0x8F, 0xD0),
                accent: c(0x4D, 0xE8, 0xFF),
                on_accent: c(0x04, 0x12, 0x1A),
                widget_bg: c(0x1E, 0x12, 0x40),
                widget_hover: c(0x2C, 0x1B, 0x5C),
                border: c(0x5A, 0x3F, 0xA0),
                selection: c(0xFF, 0x5C, 0xE1),
                progress_track: c(0x1E, 0x12, 0x40),
                radius: 12.0,
                opacity: 0.97,
                overlay: OverlayEffects {
                    glow: true,
                    blur: true,
                    neon: true,
                    pixel_frame: false,
                },
            },
            Self::Cherry => Theme {
                name: "Cherry".into(),
                window_bg: c(0x1A, 0x0A, 0x0F),
                window_bg_alt: c(0x33, 0x10, 0x1C),
                panel_bg: c(0x22, 0x10, 0x1A),
                text: c(0xFF, 0xE9, 0xEE),
                text_muted: c(0xC9, 0x8A, 0x9C),
                accent: c(0xFF, 0x4D, 0x6D),
                on_accent: c(0x2A, 0x08, 0x10),
                widget_bg: c(0x35, 0x17, 0x23),
                widget_hover: c(0x4A, 0x1F, 0x30),
                border: c(0x7A, 0x2A, 0x44),
                selection: c(0xFF, 0x8F, 0xA3),
                progress_track: c(0x35, 0x17, 0x23),
                radius: 14.0,
                opacity: 0.97,
                overlay: OverlayEffects {
                    glow: true,
                    blur: false,
                    neon: true,
                    pixel_frame: false,
                },
            },
            Self::MinimalLight => Theme {
                name: "Minimal Light".into(),
                window_bg: c(0xFA, 0xFA, 0xFA),
                window_bg_alt: c(0xF0, 0xF1, 0xF5),
                panel_bg: c(0xFF, 0xFF, 0xFF),
                text: c(0x1A, 0x1A, 0x1A),
                text_muted: c(0x6B, 0x72, 0x80),
                accent: c(0x25, 0x63, 0xEB),
                on_accent: c(0xFF, 0xFF, 0xFF),
                widget_bg: c(0xFF, 0xFF, 0xFF),
                widget_hover: c(0xEE, 0xF2, 0xFF),
                border: c(0xD1, 0xD5, 0xDB),
                selection: c(0xBF, 0xDB, 0xFE),
                progress_track: c(0xE5, 0xE7, 0xEB),
                radius: 6.0,
                opacity: 1.0,
                overlay: OverlayEffects {
                    glow: false,
                    blur: true,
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
        self.radius = if self.radius.is_finite() { self.radius.clamp(0.0, 24.0) } else { 8.0 };
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.3, 1.0) } else { 1.0 };
        if self.name.trim().is_empty() {
            self.name = "Custom".into();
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
        let theme = Theme::from_toml("name = \"OnlyName\"\nopacity = 9.0\nradius = -3.0\n").unwrap();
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
}
