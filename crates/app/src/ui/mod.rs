//! Shared UI helpers: glass cards, procedural icons, seek bars, buttons.

pub mod effects;
pub mod player;
pub mod settings;
pub mod themes;

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Painter, Pos2, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, Ui,
};
use mp_theme::Theme;

use crate::theme_ext::{c32, c32a};

/// Translucent rounded "glass" card used for all content blocks.
pub fn card(theme: &Theme) -> Frame {
    Frame::new()
        .fill(c32a(theme.panel_bg, 0.72 * theme.opacity))
        .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.65)))
        .corner_radius(CornerRadius::same(
            theme.radius.round().clamp(6.0, 26.0) as u8
        ))
        .inner_margin(Margin::same(18))
}

/// Formats seconds as `m:ss` (or `h:mm:ss` for long tracks).
pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Icons painted procedurally (no icon fonts / images).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Prev,
    Next,
    Volume,
    Mute,
    Shuffle,
    Repeat,
    Palette,
    Sliders,
    Gear,
    Home,
    Overlay,
    Close,
    Music,
    Expand,
}

/// Paints `icon` centered inside `rect` using `color`.
#[allow(clippy::too_many_lines)]
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new((s * 0.10).max(1.5), color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment(
            [
                pos2(c.x + a.0 * s, c.y + a.1 * s),
                pos2(c.x + b.0 * s, c.y + b.1 * s),
            ],
            stroke,
        );
    };
    let poly = |points: &[(f32, f32)]| {
        let pts: Vec<Pos2> = points
            .iter()
            .map(|(x, y)| pos2(c.x + x * s, c.y + y * s))
            .collect();
        painter.add(Shape::line(pts, stroke));
    };
    match icon {
        Icon::Play => {
            let r = s * 0.5;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c.x - r * 0.48, c.y - r * 0.70),
                    pos2(c.x + r * 0.74, c.y),
                    pos2(c.x - r * 0.48, c.y + r * 0.70),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let bar = vec2(s * 0.17, s * 0.58);
            for dx in [-s * 0.16, s * 0.16] {
                let r = Rect::from_center_size(c + vec2(dx, 0.0), bar);
                painter.rect_filled(r, s * 0.05, color);
            }
        }
        Icon::Prev => {
            let tri = s * 0.5;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c.x + tri * 0.22, c.y - tri * 0.66),
                    pos2(c.x - tri * 0.66, c.y),
                    pos2(c.x + tri * 0.22, c.y + tri * 0.66),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = Rect::from_center_size(c + vec2(-s * 0.33, 0.0), vec2(s * 0.10, s * 0.60));
            painter.rect_filled(bar, s * 0.04, color);
        }
        Icon::Next => {
            let tri = s * 0.5;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c.x - tri * 0.22, c.y - tri * 0.66),
                    pos2(c.x + tri * 0.66, c.y),
                    pos2(c.x - tri * 0.22, c.y + tri * 0.66),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = Rect::from_center_size(c + vec2(s * 0.33, 0.0), vec2(s * 0.10, s * 0.60));
            painter.rect_filled(bar, s * 0.04, color);
        }
        Icon::Volume | Icon::Mute => {
            let body = Rect::from_center_size(c + vec2(-s * 0.26, 0.0), vec2(s * 0.18, s * 0.28));
            painter.rect_filled(body, s * 0.03, color);
            let cone = [
                pos2(c.x - s * 0.18, c.y - s * 0.15),
                pos2(c.x + s * 0.00, c.y - s * 0.33),
                pos2(c.x + s * 0.00, c.y + s * 0.33),
                pos2(c.x - s * 0.18, c.y + s * 0.15),
            ];
            painter.add(Shape::convex_polygon(cone.to_vec(), color, Stroke::NONE));
            if icon == Icon::Mute {
                line((0.12, -0.14), (0.34, 0.14));
                line((0.34, -0.14), (0.12, 0.14));
            } else {
                for radius in [s * 0.18, s * 0.32] {
                    let center = c;
                    let pts: Vec<Pos2> = (-4..=4)
                        .map(|i| {
                            let a = (i as f32 / 4.0) * 0.85;
                            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
                        })
                        .collect();
                    painter.add(Shape::line(pts, Stroke::new((s * 0.07).max(1.5), color)));
                }
            }
        }
        Icon::Shuffle => {
            poly(&[(-0.38, -0.24), (-0.12, -0.24), (0.14, 0.24), (0.36, 0.24)]);
            poly(&[(-0.38, 0.24), (-0.12, 0.24), (0.14, -0.24), (0.36, -0.24)]);
            poly(&[(0.24, -0.36), (0.38, -0.24), (0.24, -0.12)]);
            poly(&[(0.24, 0.12), (0.38, 0.24), (0.24, 0.36)]);
        }
        Icon::Repeat => {
            poly(&[(0.16, -0.28), (-0.24, -0.28), (-0.34, -0.18), (-0.34, 0.0)]);
            poly(&[(0.28, -0.38), (0.16, -0.28), (0.28, -0.18)]);
            poly(&[(-0.16, 0.28), (0.24, 0.28), (0.34, 0.18), (0.34, 0.0)]);
            poly(&[(-0.28, 0.38), (-0.16, 0.28), (-0.28, 0.18)]);
        }
        Icon::Close => {
            line((-0.28, -0.28), (0.28, 0.28));
            line((0.28, -0.28), (-0.28, 0.28));
        }
        Icon::Palette => {
            painter.circle_stroke(c, s * 0.36, stroke);
            for (dx, dy) in [(-0.14, -0.10), (0.02, -0.18), (0.16, -0.04)] {
                painter.circle_filled(pos2(c.x + dx * s, c.y + dy * s), s * 0.055, color);
            }
            painter.circle_filled(pos2(c.x - 0.04 * s, c.y + 0.15 * s), s * 0.06, color);
        }
        Icon::Sliders => {
            for (y, knob) in [(-0.26, -0.10), (0.0, 0.16), (0.26, -0.20)] {
                line((-0.38, y), (0.38, y));
                painter.circle_filled(pos2(c.x + knob * s, c.y + y * s), s * 0.085, color);
            }
        }
        Icon::Gear => {
            painter.circle_stroke(c, s * 0.22, stroke);
            painter.circle_filled(c, s * 0.07, color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = a.sin_cos();
                painter.line_segment(
                    [
                        pos2(c.x + cos * s * 0.30, c.y + sin * s * 0.30),
                        pos2(c.x + cos * s * 0.42, c.y + sin * s * 0.42),
                    ],
                    Stroke::new((s * 0.12).max(2.0), color),
                );
            }
        }
        Icon::Home => {
            poly(&[(-0.40, -0.02), (0.0, -0.38), (0.40, -0.02)]);
            poly(&[(-0.28, -0.10), (-0.28, 0.34), (0.28, 0.34), (0.28, -0.10)]);
            line((0.0, 0.34), (0.0, 0.08));
        }
        Icon::Overlay => {
            let back =
                Rect::from_center_size(c + vec2(s * 0.09, -s * 0.09), vec2(s * 0.58, s * 0.46));
            painter.rect_stroke(back, s * 0.10, stroke, StrokeKind::Inside);
            let front =
                Rect::from_center_size(c + vec2(-s * 0.08, s * 0.08), vec2(s * 0.58, s * 0.46));
            painter.rect_filled(front, s * 0.10, color);
        }
        Icon::Music => {
            painter.circle_filled(pos2(c.x - s * 0.18, c.y + 0.24 * s), s * 0.12, color);
            painter.circle_filled(pos2(c.x + 0.20 * s, c.y + 0.16 * s), s * 0.12, color);
            line((-0.07, 0.24), (-0.07, -0.26));
            line((0.31, 0.16), (0.31, -0.34));
            poly(&[(-0.07, -0.26), (0.31, -0.34), (0.31, -0.20), (-0.07, -0.12)]);
        }
        Icon::Expand => {
            line((-0.28, 0.28), (0.28, -0.28));
            poly(&[(0.04, -0.28), (0.28, -0.28), (0.28, -0.04)]);
            poly(&[(-0.04, 0.28), (-0.28, 0.28), (-0.28, 0.04)]);
        }
    }
}

/// Round procedurally painted icon button.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    theme: &Theme,
    primary: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), sense);
    let hovered = resp.hovered() && enabled;
    let pressed = resp.is_pointer_button_down_on() && enabled;
    let painter = ui.painter();
    let center = rect.center();
    let radius = size / 2.0;

    let (bg, border, fg) = if primary {
        let bg = if !enabled {
            c32a(theme.accent, 0.30)
        } else if pressed {
            c32(theme.accent.lerp(theme.on_accent, 0.18))
        } else if hovered {
            c32(theme.accent.lerp(theme.on_accent, 0.10))
        } else {
            c32(theme.accent)
        };
        let fg = c32a(theme.on_accent, if enabled { 1.0 } else { 0.6 });
        (bg, None, fg)
    } else {
        let bg = if !enabled {
            c32a(theme.widget_bg, 0.45)
        } else if pressed {
            c32a(theme.accent, 0.32)
        } else if hovered {
            c32a(theme.widget_hover, 0.95)
        } else {
            c32a(theme.widget_bg, 0.78)
        };
        let fg = if enabled {
            c32(theme.text)
        } else {
            c32a(theme.text_muted, 0.5)
        };
        (bg, Some(Stroke::new(1.0_f32, c32a(theme.border, 0.8))), fg)
    };

    if primary && enabled {
        painter.circle_filled(
            center,
            radius + if hovered { 7.0 } else { 5.0 },
            c32a(theme.accent, if hovered { 0.22 } else { 0.12 }),
        );
    }
    painter.circle_filled(center, radius, bg);
    if let Some(border) = border {
        painter.circle_stroke(center, (radius - 0.5).max(0.0), border);
    }
    paint_icon(painter, rect.shrink(size * 0.25), icon, fg);
    resp
}

/// Vertical icon + label button for the right-hand navigation rail.
pub fn rail_button(ui: &mut Ui, icon: Icon, label: &str, active: bool, theme: &Theme) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(52.0, 54.0), Sense::click());
    let painter = ui.painter();
    let hovered = resp.hovered();
    if active {
        painter.rect_filled(rect, 14.0, c32a(theme.accent, 0.16));
        painter.rect_stroke(
            rect,
            14.0,
            Stroke::new(1.0_f32, c32a(theme.accent, 0.55)),
            StrokeKind::Inside,
        );
        let bar = Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 24.0));
        painter.rect_filled(bar, 2.0, c32(theme.accent));
    } else if hovered {
        painter.rect_filled(rect, 14.0, c32a(theme.widget_hover, 0.75));
    }
    let color = if active {
        c32(theme.accent)
    } else if hovered {
        c32(theme.text)
    } else {
        c32a(theme.text_muted, 0.95)
    };
    let icon_rect =
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 21.0), vec2(22.0, 22.0));
    paint_icon(painter, icon_rect, icon, color);
    painter.text(
        pos2(rect.center().x, rect.bottom() - 12.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.5),
        color,
    );
    resp
}

/// Interactive slim progress/seek bar. Returns the requested position in
/// seconds while the user clicks or drags it.
pub fn seek_bar(ui: &mut Ui, position: f64, duration: f64, theme: &Theme) -> Option<f64> {
    let width = ui.available_width().max(60.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click_and_drag());
    let enabled = duration > 0.0;
    let hovered = resp.hovered() && enabled;
    let dragging = resp.dragged() && enabled;
    let pointer = if enabled && (resp.clicked() || dragging) {
        resp.interact_pointer_pos()
    } else {
        None
    };
    let frac = match pointer {
        Some(p) => ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
        None if duration > 0.0 => (position / duration).clamp(0.0, 1.0) as f32,
        None => 0.0,
    };

    let painter = ui.painter();
    let cy = rect.center().y;
    let track_h = if hovered || dragging { 6.0 } else { 4.0 };
    let track = Rect::from_min_max(
        pos2(rect.left(), cy - track_h / 2.0),
        pos2(rect.right(), cy + track_h / 2.0),
    );
    painter.rect_filled(track, track_h / 2.0, c32a(theme.progress_track, 0.95));
    if frac > 0.0 {
        let fill = Rect::from_min_size(
            track.min,
            vec2((track.width() * frac).max(track_h), track.height()),
        );
        painter.rect_filled(fill, track_h / 2.0, c32(theme.accent));
    }
    if enabled && (hovered || dragging) {
        let x = rect.left() + rect.width() * frac;
        painter.circle_filled(pos2(x, cy), 8.0, c32a(theme.accent, 0.25));
        painter.circle_filled(pos2(x, cy), 4.5, c32(theme.accent));
    }
    pointer.map(|p| {
        f64::from(((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)) * duration
    })
}

/// Waveform-styled seek bar for the bottom mini player.
pub fn wave_seek_bar(ui: &mut Ui, position: f64, duration: f64, theme: &Theme) -> Option<f64> {
    let width = ui.available_width().max(60.0);
    let height = 28.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let enabled = duration > 0.0;
    let pointer = if enabled && (resp.clicked() || resp.dragged()) {
        resp.interact_pointer_pos()
    } else {
        None
    };
    let frac = match pointer {
        Some(p) => ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
        None if duration > 0.0 => (position / duration).clamp(0.0, 1.0) as f32,
        None => 0.0,
    };
    let painter = ui.painter();
    let bars = ((rect.width() / 5.0).floor() as usize).clamp(12, 160);
    let gap = 2.0;
    let bar_w = ((rect.width() - gap * (bars as f32 - 1.0)) / bars as f32).max(1.0);
    let hovered = resp.hovered();
    for i in 0..bars {
        let t = i as f32;
        let wave = 0.45 + 0.30 * (t * 0.61).sin() + 0.25 * (t * 0.23 + 1.3).sin();
        let h = (4.0 + wave.abs() * (height - 6.0)).clamp(4.0, height);
        let x = rect.left() + i as f32 * (bar_w + gap);
        let bar = Rect::from_min_size(pos2(x, rect.center().y - h / 2.0), vec2(bar_w, h));
        let played = (i as f32 + 0.5) / bars as f32 <= frac;
        let color = if played {
            c32(theme.accent)
        } else if hovered {
            c32a(theme.text_muted, 0.55)
        } else {
            c32a(theme.progress_track, 1.0)
        };
        painter.rect_filled(bar, bar_w / 2.0, color);
    }
    pointer.map(|p| {
        f64::from(((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)) * duration
    })
}

/// Accent-colored primary button.
pub fn primary_button(ui: &mut Ui, text: &str, theme: &Theme) -> Response {
    let radius = CornerRadius::same(theme.radius.round().clamp(6.0, 20.0) as u8);
    let button = egui::Button::new(
        egui::RichText::new(text)
            .strong()
            .color(c32(theme.on_accent)),
    )
    .fill(c32(theme.accent))
    .stroke(Stroke::NONE)
    .corner_radius(radius);
    ui.add(button)
}

/// Outlined secondary button.
pub fn ghost_button(ui: &mut Ui, text: &str, theme: &Theme) -> Response {
    let radius = CornerRadius::same(theme.radius.round().clamp(6.0, 20.0) as u8);
    let button = egui::Button::new(egui::RichText::new(text).color(c32(theme.text)))
        .fill(c32a(theme.widget_bg, 0.72))
        .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.85)))
        .corner_radius(radius);
    ui.add(button)
}

/// Small rounded label ("chip").
pub fn chip(ui: &mut Ui, text: &str, theme: &Theme) {
    Frame::new()
        .fill(c32a(theme.widget_bg, 0.92))
        .stroke(Stroke::new(1.0_f32, c32a(theme.accent, 0.5)))
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .small()
                    .strong()
                    .color(c32(theme.accent)),
            );
        });
}

/// Draws a cover thumbnail inside `rect` (rounded). Without a texture it
/// paints a small gradient tile with a music note.
pub fn paint_tile(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    texture: Option<&egui::TextureHandle>,
    theme: &Theme,
    highlight: bool,
) {
    if let Some(texture) = texture {
        let uv = cover_uv(rect.size(), texture.size_vec2());
        painter.image(texture.id(), rect, uv, Color32::WHITE);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, c32a(theme.text, 0.14)),
            StrokeKind::Inside,
        );
        return;
    }
    let base = if highlight {
        c32(theme.accent)
    } else {
        c32a(theme.widget_bg, 0.95)
    };
    let top_left = c32a(theme.accent, if highlight { 0.9 } else { 0.35 });
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top_left);
    mesh.colored_vertex(rect.right_top(), base);
    mesh.colored_vertex(rect.left_bottom(), base);
    mesh.colored_vertex(rect.right_bottom(), c32a(theme.window_bg, 0.9));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
    let icon_color = if highlight {
        c32(theme.on_accent)
    } else {
        c32a(theme.text_muted, 0.85)
    };
    paint_icon(
        painter,
        rect.shrink(rect.width() * 0.28),
        Icon::Music,
        icon_color,
    );
}

/// UV rectangle that crops `image` to fill `screen` ("cover").
pub fn cover_uv(screen: egui::Vec2, image: egui::Vec2) -> Rect {
    let screen_aspect = (screen.x / screen.y.max(1.0)).max(0.01);
    let image_aspect = (image.x / image.y.max(1.0)).max(0.01);
    if image_aspect > screen_aspect {
        let w = screen_aspect / image_aspect;
        let x0 = (1.0 - w) * 0.5;
        Rect::from_min_max(pos2(x0, 0.0), pos2(x0 + w, 1.0))
    } else {
        let h = image_aspect / screen_aspect;
        let y0 = (1.0 - h) * 0.5;
        Rect::from_min_max(pos2(0.0, y0), pos2(1.0, y0 + h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_formatting() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(65.4), "1:05");
        assert_eq!(format_time(3661.0), "1:01:01");
        assert_eq!(format_time(-5.0), "0:00");
    }
}
