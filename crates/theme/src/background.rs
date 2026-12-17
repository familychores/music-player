//! Window background description.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::Rgba;

/// How the window background is painted.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Background {
    /// Use the active theme's `window_bg` (and `window_bg_alt` as a soft gradient).
    #[default]
    ThemeDefault,
    /// One flat color.
    Solid { color: Rgba },
    /// Linear gradient between two colors, `angle_deg` measured clockwise from "to the right".
    Gradient {
        from: Rgba,
        to: Rgba,
        angle_deg: f32,
    },
    /// Soft procedural blur: glowing blobs of `accent` over `color`.
    Blur {
        color: Rgba,
        accent: Rgba,
        radius: f32,
    },
    /// User image from disk, optionally dimmed and blurred.
    Image { path: PathBuf, dim: f32, blur: f32 },
}

impl Background {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::ThemeDefault => "theme",
            Self::Solid { .. } => "solid",
            Self::Gradient { .. } => "gradient",
            Self::Blur { .. } => "blur",
            Self::Image { .. } => "image",
        }
    }
}
