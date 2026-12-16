//! Shared UI helpers: cards, procedurally painted icons, seek bar, cover art.

pub mod cat;
pub mod effects;
pub mod lyrics;
pub mod player;
pub mod queue;
pub mod search;
pub mod settings;
pub mod themes;

use egui::{
    pos2, vec2, Color32, CornerRadius, Frame, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui,
};
use mp_theme::Theme;

use crate::theme_ext::{c32, c32a};

/// A translucent rounded card used for all content blocks.
pub fn card(theme: &Theme) -> Frame {
    Frame::new()
        .fill(c32a(theme.panel_bg, 0.84 * theme.opacity))
        .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.85)))
        .corner_radius(CornerRadius::same(theme.radius.round().clamp(4.0, 24.0) as u8))
        .inner_margin(16.0)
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
    Stop,
    Volume,
    Mute,
}

/// Paints `icon` centered inside `rect` using `color`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new((s * 0.11).max(1.5), color);
    match icon {
        Icon::Play => {
            let r = s * 0.5;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c.x - r * 0.55, c.y - r * 0.78),
                    pos2(c.x + r * 0.80, c.y),
                    pos2(c.x - r * 0.55, c.y + r * 0.78),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let bar = vec2(s * 0.17, s * 0.62);
            for dx in [-s * 0.16, s * 0.16] {
                let r = Rect::from_center_size(c + vec2(dx, 0.0), bar);
                painter.rect_filled(r, s * 0.05, color);
            }
        }
        Icon::Prev => {
            let tri = s * 0.5;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c.x + tri * 0.20, c.y - tri * 0.72),
                    pos2(c.x - tri * 0.72, c.y),
                    pos2(c.x + tri * 0.20, c.y + tri * 0.72),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = Rect::from_center_size(c + vec2(-s * 0.34, 0.0), vec2(s * 0.12, s * 0.62));
            painter.rect_filled(bar, s * 0.04, color);
        }
        Icon::Next => {
            let tri = s * 0.5;
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(c.x - tri * 0.20, c.y - tri * 0.72),
                    pos2(c.x + tri * 0.72, c.y),
                    pos2(c.x - tri * 0.20, c.y + tri * 0.72),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = Rect::from_center_size(c + vec2(s * 0.34, 0.0), vec2(s * 0.12, s * 0.62));
            painter.rect_filled(bar, s * 0.04, color);
        }
        Icon::Stop => {
            let r = Rect::from_center_size(c, vec2(s * 0.48, s * 0.48));
            painter.rect_filled(r, s * 0.07, color);
        }
        Icon::Volume | Icon::Mute => {
            let body = Rect::from_center_size(c + vec2(-s * 0.24, 0.0), vec2(s * 0.22, s * 0.3));
            painter.rect_filled(body, s * 0.03, color);
            let cone = [
                pos2(c.x - s * 0.15, c.y - s * 0.16),
                pos2(c.x + s * 0.03, c.y - s * 0.36),
                pos2(c.x + s * 0.03, c.y + s * 0.36),
                pos2(c.x - s * 0.15, c.y + s * 0.16),
            ];
            painter.add(Shape::convex_polygon(cone.to_vec(), color, Stroke::NONE));
            if icon == Icon::Mute {
                let x0 = pos2(c.x + s * 0.15, c.y - s * 0.15);
                let x1 = pos2(c.x + s * 0.38, c.y + s * 0.15);
                painter.line_segment([x0, x1], stroke);
                painter.line_segment([pos2(x0.x, x1.y), pos2(x1.x, x0.y)], stroke);
            } else {
                for radius in [s * 0.2, s * 0.35] {
                    let center = c + vec2(s * 0.0, 0.0);
                    let pts: Vec<Pos2> = (-4..=4)
                        .map(|i| {
                            let a = (i as f32 / 4.0) * 0.85;
                            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
                        })
                        .collect();
                    painter.add(Shape::line(
                        pts,
                        Stroke::new((s * 0.075).max(1.5), color),
                    ));
                }
            }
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
            c32a(theme.accent, 0.35)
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
            c32a(theme.widget_bg, 0.5)
        } else if pressed {
            c32(theme.selection)
        } else if hovered {
            c32(theme.widget_hover)
        } else {
            c32a(theme.widget_bg, 0.9)
        };
        let fg = if enabled {
            c32(theme.text)
        } else {
            c32a(theme.text_muted, 0.55)
        };
        (bg, Some(Stroke::new(1.0_f32, c32(theme.border))), fg)
    };

    painter.circle_filled(center, radius, bg);
    if let Some(border) = border {
        painter.circle_stroke(center, (radius - 0.5).max(0.0), border);
    }
    if hovered && primary {
        painter.circle_stroke(center, radius + 1.5, Stroke::new(1.5_f32, c32a(theme.accent, 0.35)));
    }
    paint_icon(painter, rect.shrink(size * 0.24), icon, fg);
    resp
}

/// Interactive progress/seek bar. Returns the requested position in seconds
/// while the user clicks or drags it.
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
    let track = Rect::from_min_max(
        pos2(rect.left(), cy - 2.0),
        pos2(rect.right(), cy + 2.0),
    );
    painter.rect_filled(track, 2.0, c32a(theme.progress_track, 0.95));
    if frac > 0.0 {
        let fill = Rect::from_min_size(
            track.min,
            vec2((track.width() * frac).max(2.0), track.height()),
        );
        painter.rect_filled(fill, 2.0, c32(theme.accent));
    }
    let knob = if hovered || dragging { 7.0 } else { 5.0 };
    if enabled {
        painter.circle_filled(
            pos2(rect.left() + rect.width() * frac, cy),
            knob,
            c32(theme.accent),
        );
    }
    pointer.map(|p| f64::from(((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)) * duration)
}

/// Draws the procedural album-art placeholder (a vinyl record).
pub fn cover_placeholder(ui: &mut Ui, size: f32, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter();
    let radius = theme.radius.clamp(4.0, 24.0);
    painter.rect_filled(rect, radius, c32a(theme.window_bg_alt, 0.95));
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, c32(theme.border)),
        StrokeKind::Inside,
    );
    let c = rect.center();
    let disc = size * 0.36;
    painter.circle_filled(c, disc, Color32::from_rgb(0x12, 0x12, 0x18));
    for i in 1..=4 {
        painter.circle_stroke(
            c,
            disc * (0.28 + 0.16 * i as f32),
            Stroke::new(1.0_f32, c32a(theme.text_muted, 0.22)),
        );
    }
    painter.circle_filled(c, disc * 0.34, c32(theme.accent));
    painter.circle_filled(c, (disc * 0.07).max(2.0), c32(theme.window_bg));
}

/// Accent-colored primary button.
pub fn primary_button(ui: &mut Ui, text: &str, theme: &Theme) -> Response {
    let radius = CornerRadius::same(theme.radius.round().clamp(4.0, 24.0) as u8);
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
    let radius = CornerRadius::same(theme.radius.round().clamp(4.0, 24.0) as u8);
    let button = egui::Button::new(egui::RichText::new(text).color(c32(theme.text)))
        .fill(c32a(theme.widget_bg, 0.88))
        .stroke(Stroke::new(1.0_f32, c32(theme.border)))
        .corner_radius(radius);
    ui.add(button)
}

/// Small rounded label ("chip").
pub fn chip(ui: &mut Ui, text: &str, theme: &Theme) {
    Frame::new()
        .fill(c32a(theme.accent, 0.16))
        .stroke(Stroke::new(1.0_f32, c32a(theme.accent, 0.4)))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).small().color(c32(theme.accent)));
        });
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
