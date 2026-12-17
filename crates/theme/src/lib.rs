//! Themes, colors and background descriptions for the music player.
//!
//! This crate is UI-agnostic: it only describes colors and style values.
//! Drawing happens in the `app` and `overlay` crates.

mod background;
mod color;
mod theme;

pub use background::Background;
pub use color::Rgba;
pub use theme::{BuiltinTheme, OverlayEffects, Theme};

use std::fmt;

/// Errors produced when parsing or saving themes and colors.
#[derive(Debug)]
pub enum ThemeError {
    /// A color string was not a valid `#RGB`, `#RRGGBB` or `#RRGGBBAA` value.
    Color(String),
    /// TOML decoding failed.
    Toml(toml::de::Error),
    /// TOML encoding failed.
    Serialize(toml::ser::Error),
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Color(s) => write!(
                f,
                "invalid color {s:?}: expected #RGB, #RRGGBB or #RRGGBBAA"
            ),
            Self::Toml(e) => write!(f, "invalid theme TOML: {e}"),
            Self::Serialize(e) => write!(f, "failed to encode theme: {e}"),
        }
    }
}

impl std::error::Error for ThemeError {}

impl From<toml::de::Error> for ThemeError {
    fn from(e: toml::de::Error) -> Self {
        Self::Toml(e)
    }
}

impl From<toml::ser::Error> for ThemeError {
    fn from(e: toml::ser::Error) -> Self {
        Self::Serialize(e)
    }
}
