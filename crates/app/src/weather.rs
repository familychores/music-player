//! Procedural weather overlays (rain / snow) painted over the window
//! background. Particles are deterministic functions of time, so there is no
//! per-particle state to allocate or synchronise; the scene stays alive only
//! while the effect is enabled and requests ~30 fps repaints.

use egui::{pos2, vec2, Color32, Context, Painter, Rect, Stroke};
use mp_theme::Theme;
use serde::{Deserialize, Serialize};

use crate::theme_ext::is_dark;

/// Weather effect selected by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Weather {
    #[default]
    Off,
    Rain,
    Snow,
}

impl Weather {
    pub const ALL: [Weather; 3] = [Weather::Off, Weather::Rain, Weather::Snow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Без осадков",
            Self::Rain => "Дождь",
            Self::Snow => "Снег",
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Deterministic pseudo-random value in `0.0..1.0` for particle `i`, channel `k`.
fn hash01(i: u32, k: u32) -> f32 {
    let mut x = i
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(k.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(0x27D4_EB2F);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65_535.0
}

fn particle_color(theme: &Theme, alpha: f32) -> Color32 {
    let base = if is_dark(theme) {
        theme.text
    } else {
        theme.window_bg
    };
    let [r, g, b, _] = base.to_f32();
    Color32::from_rgba_unmultiplied(
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Paints rain or snow over `screen` in the background layer (below panels).
/// Returns `true` when the effect is active.
pub fn paint(ctx: &Context, screen: Rect, theme: &Theme, weather: Weather, intensity: f32) -> bool {
    if !weather.is_active() {
        return false;
    }
    let time = ctx.input(|i| i.time) as f32;
    let intensity = intensity.clamp(0.1, 1.0);
    let painter = ctx.layer_painter(egui::LayerId::background());
    match weather {
        Weather::Off => false,
        Weather::Rain => {
            paint_rain(&painter, screen, theme, time, intensity);
            true
        }
        Weather::Snow => {
            paint_snow(&painter, screen, theme, time, intensity);
            true
        }
    }
}

fn paint_rain(painter: &Painter, screen: Rect, theme: &Theme, time: f32, intensity: f32) {
    let count = (150.0 * intensity).round() as u32;
    let wind = 0.22_f32;
    for i in 0..count {
        let depth = 0.35 + 0.65 * hash01(i, 1); // 0.35 (far) .. 1.0 (near)
        let speed = (620.0 + 680.0 * hash01(i, 2)) * depth;
        let len = (10.0 + 22.0 * hash01(i, 3)) * depth;
        let x0 = hash01(i, 4) * (screen.width() + 240.0) - 120.0;
        let y0 = hash01(i, 5) * (screen.height() + 120.0);
        let travel = screen.height() + 140.0;
        let y = (y0 + time * speed) % travel - 70.0;
        let x = (x0 + y * wind) % (screen.width() + 160.0) - 80.0;
        let start = pos2(screen.left() + x, screen.top() + y);
        let end = pos2(start.x - len * wind, start.y + len);
        let alpha = (0.10 + 0.30 * depth) * (0.6 + 0.4 * hash01(i, 6));
        let color = particle_color(theme, alpha);
        painter.line_segment([start, end], Stroke::new(0.8 + 0.9 * depth, color));
    }
    // A few short foreground streaks for parallax.
    let drops = (22.0 * intensity).round() as u32;
    for i in 0..drops {
        let speed = 1100.0 + 700.0 * hash01(i + 500, 2);
        let len = 26.0 + 18.0 * hash01(i + 500, 3);
        let x0 = hash01(i + 500, 4) * (screen.width() + 240.0) - 120.0;
        let y0 = hash01(i + 500, 5) * (screen.height() + 160.0);
        let y = (y0 + time * speed) % (screen.height() + 160.0) - 80.0;
        let x = (x0 + y * wind) % (screen.width() + 160.0) - 80.0;
        let start = pos2(screen.left() + x, screen.top() + y);
        let end = pos2(start.x - len * wind, start.y + len);
        painter.line_segment(
            [start, end],
            Stroke::new(1.7_f32, particle_color(theme, 0.24)),
        );
    }
}

fn paint_snow(painter: &Painter, screen: Rect, theme: &Theme, time: f32, intensity: f32) {
    let count = (120.0 * intensity).round() as u32;
    for i in 0..count {
        let depth = 0.3 + 0.7 * hash01(i, 11);
        let speed = (26.0 + 58.0 * hash01(i, 12)) * depth;
        let radius = (1.1 + 2.8 * hash01(i, 13)) * depth;
        let x0 = hash01(i, 14) * (screen.width() + 60.0) - 30.0;
        let y0 = hash01(i, 15) * (screen.height() + 60.0);
        let travel = screen.height() + 80.0;
        let y = (y0 + time * speed) % travel - 40.0;
        let sway = (time * (0.6 + 1.1 * hash01(i, 16)) + hash01(i, 17) * std::f32::consts::TAU)
            .sin()
            * (8.0 + 22.0 * depth);
        let x = (x0 + sway + time * 7.0 * depth) % (screen.width() + 40.0) - 20.0;
        let center = pos2(screen.left() + x, screen.top() + y);
        let alpha = (0.28 + 0.55 * depth) * (0.65 + 0.35 * hash01(i, 18));
        // Soft halo + bright core.
        painter.circle_filled(center, radius * 2.1, particle_color(theme, alpha * 0.22));
        painter.circle_filled(center, radius, particle_color(theme, alpha));
    }
    // Twinkling snow glints.
    let glints = (18.0 * intensity).round() as u32;
    for i in 0..glints {
        let x = hash01(i + 900, 1) * screen.width();
        let y = hash01(i + 900, 2) * screen.height();
        let twinkle = 0.25
            + 0.75
                * ((time * (0.9 + hash01(i, 3)) + hash01(i, 4) * std::f32::consts::TAU).sin()
                    * 0.5
                    + 0.5);
        let size = 1.2 + 1.6 * hash01(i + 900, 5);
        let center = screen.left_top() + vec2(x, y);
        painter.circle_filled(center, size * 2.4, particle_color(theme, 0.08 * twinkle));
        painter.circle_filled(center, size * 0.7, particle_color(theme, 0.55 * twinkle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_labels_and_activity() {
        assert!(!Weather::Off.is_active());
        assert!(Weather::Rain.is_active());
        assert!(Weather::Snow.is_active());
        assert_eq!(Weather::ALL.len(), 3);
        let labels: Vec<&str> = Weather::ALL.iter().map(|w| w.label()).collect();
        assert!(labels.iter().all(|l| !l.is_empty()));
    }

    #[test]
    fn weather_roundtrips_through_toml() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct Wrapper {
            weather: Weather,
        }
        let w = Wrapper {
            weather: Weather::Snow,
        };
        let text = toml::to_string(&w).unwrap();
        assert!(text.contains("snow"));
        let back: Wrapper = toml::from_str(&text).unwrap();
        assert_eq!(w, back);
    }
}
