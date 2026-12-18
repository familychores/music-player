//! Frameless, transparent, always-on-top overlay viewport.
//!
//! The overlay is a second viewport of the same process
//! (`Context::show_viewport_deferred`), sharing state with the main window
//! through [`OverlayShared`]. It is pinned to the top-center of the primary
//! monitor and shows a compact theme-aware frosted-glass pill with cover art,
//! title, artist, progress line, transport and volume. Theme-driven effects:
//! glow, blur (frosted), neon and a pixel frame.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, CentralPanel, Color32, FontId, Frame, Layout, Painter, Pos2, Rect, RichText, Sense,
    Shape, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, ViewportBuilder, ViewportCommand,
    ViewportId, WindowLevel,
};
use mp_theme::{Rgba, Theme};

/// Hash key of the overlay viewport id.
pub const VIEWPORT_KEY: &str = "music-player-overlay";
/// Size of the compact overlay pill: width, height (points).
pub const COMPACT_SIZE: [f32; 2] = [420.0, 68.0];
/// Distance from the top edge of the monitor (points).
pub const TOP_MARGIN: f32 = 12.0;
/// The overlay repaints at most this often while idle/paused.
pub const REDRAW_INTERVAL: Duration = Duration::from_secs(1);
/// Faster repaint cadence while playing so the progress stays alive.
pub const PLAYING_REDRAW_INTERVAL: Duration = Duration::from_millis(140);
/// Minimum time between forced re-pinning requests to the window manager.
const PIN_RETRY: Duration = Duration::from_millis(400);
/// How long the window position must stay unchanged before it becomes the pin anchor.
const PIN_SETTLE: Duration = Duration::from_millis(350);

/// Returns the overlay [`ViewportId`].
pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of(VIEWPORT_KEY)
}

/// Everything the overlay renders. Updated by the app every tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverlayModel {
    pub title: String,
    pub artist: String,
    pub position: f64,
    pub duration: f64,
    pub playing: bool,
    pub has_track: bool,
    pub volume: f32,
    pub muted: bool,
}

/// Overlay configuration shared with the main window.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayConfig {
    pub visible: bool,
    /// When enabled, all mouse input passes through the overlay to windows below.
    pub click_through: bool,
    /// Card opacity, `0.3..=1.0`.
    pub opacity: f32,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            visible: false,
            click_through: false,
            opacity: 0.92,
        }
    }
}

/// Requests sent from the overlay to the app.
#[derive(Clone, Debug, PartialEq)]
pub enum OverlayAction {
    TogglePlay,
    Next,
    Prev,
    Volume(f32),
    ToggleMute,
    /// Seek to an absolute position in seconds.
    Seek(f64),
    /// User closed the overlay window.
    Close,
}

/// State shared between the main window and the overlay viewport.
pub struct OverlayShared {
    pub model: Mutex<OverlayModel>,
    pub theme: Mutex<Theme>,
    pub config: Mutex<OverlayConfig>,
    pin_anchor: Mutex<Option<[f32; 2]>>,
    pin_seen: Mutex<Option<(Instant, [f32; 2])>>,
    pin_last_cmd: Mutex<Option<Instant>>,
    cover: Mutex<Option<TextureHandle>>,
    cover_key: Mutex<Option<String>>,
}

impl OverlayShared {
    pub fn new(theme: Theme, config: OverlayConfig, model: OverlayModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            theme: Mutex::new(theme),
            config: Mutex::new(config),
            pin_anchor: Mutex::new(None),
            pin_seen: Mutex::new(None),
            pin_last_cmd: Mutex::new(None),
            cover: Mutex::new(None),
            cover_key: Mutex::new(None),
        })
    }

    /// Replaces the model snapshot (ignores poisoned locks).
    pub fn set_model(&self, model: OverlayModel) {
        if let Ok(mut m) = self.model.lock() {
            *m = model;
        }
    }

    pub fn set_theme(&self, theme: Theme) {
        if let Ok(mut t) = self.theme.lock() {
            *t = theme;
        }
    }

    pub fn set_config(&self, config: OverlayConfig) {
        if let Ok(mut c) = self.config.lock() {
            *c = config;
        }
    }

    /// Supplies the cover texture for the current track. Pass `None` to clear.
    pub fn set_cover(&self, key: Option<String>, texture: Option<TextureHandle>) {
        if let Ok(mut k) = self.cover_key.lock() {
            *k = key;
        }
        if let Ok(mut c) = self.cover.lock() {
            *c = texture;
        }
    }

    fn cover_texture(&self) -> Option<TextureHandle> {
        self.cover.lock().ok().and_then(|c| c.clone())
    }
}

/// Transport / control icons drawn procedurally (no icon fonts needed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportIcon {
    Play,
    Pause,
    Prev,
    Next,
    Volume,
    Mute,
    Close,
}

/// Paints an icon centered inside `rect`.
pub fn draw_transport_icon(painter: &Painter, rect: Rect, icon: TransportIcon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new((s * 0.11).max(1.5), color);
    match icon {
        TransportIcon::Play => {
            let r = Rect::from_center_size(c + vec2(s * 0.04, 0.0), vec2(s * 0.52, s * 0.56));
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(r.left(), r.top()),
                    pos2(r.right(), r.center().y),
                    pos2(r.left(), r.bottom()),
                ],
                color,
                Stroke::NONE,
            ));
        }
        TransportIcon::Pause => {
            let bar = vec2(s * 0.16, s * 0.52);
            for dx in [-s * 0.15, s * 0.15] {
                let r = Rect::from_center_size(c + vec2(dx, 0.0), bar);
                painter.rect_filled(r, s * 0.04, color);
            }
        }
        TransportIcon::Prev => {
            let tri = Rect::from_center_size(c + vec2(-s * 0.08, 0.0), vec2(s * 0.42, s * 0.5));
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(tri.right(), tri.top()),
                    pos2(tri.left(), tri.center().y),
                    pos2(tri.right(), tri.bottom()),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = Rect::from_center_size(c + vec2(-s * 0.32, 0.0), vec2(s * 0.11, s * 0.52));
            painter.rect_filled(bar, s * 0.03, color);
        }
        TransportIcon::Next => {
            let tri = Rect::from_center_size(c + vec2(s * 0.08, 0.0), vec2(s * 0.42, s * 0.5));
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(tri.left(), tri.top()),
                    pos2(tri.right(), tri.center().y),
                    pos2(tri.left(), tri.bottom()),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = Rect::from_center_size(c + vec2(s * 0.32, 0.0), vec2(s * 0.11, s * 0.52));
            painter.rect_filled(bar, s * 0.03, color);
        }
        TransportIcon::Volume | TransportIcon::Mute => {
            let body = Rect::from_center_size(c + vec2(-s * 0.22, 0.0), vec2(s * 0.22, s * 0.3));
            painter.rect_filled(body, s * 0.03, color);
            let cone = [
                pos2(c.x - s * 0.13, c.y - s * 0.16),
                pos2(c.x + s * 0.04, c.y - s * 0.36),
                pos2(c.x + s * 0.04, c.y + s * 0.36),
                pos2(c.x - s * 0.13, c.y + s * 0.16),
            ];
            painter.add(Shape::convex_polygon(cone.to_vec(), color, Stroke::NONE));
            if icon == TransportIcon::Mute {
                let x0 = c + vec2(s * 0.14, -s * 0.14);
                let x1 = c + vec2(s * 0.36, s * 0.14);
                painter.line_segment([x0, x1], stroke);
                painter.line_segment([pos2(x1.x, x0.y), pos2(x0.x, x1.y)], stroke);
            } else {
                for (radius, width) in [(s * 0.2, 1.6_f32), (s * 0.34, 1.6_f32)] {
                    let center = c + vec2(s * 0.02, 0.0);
                    let pts: Vec<Pos2> = (-4..=4)
                        .map(|i| {
                            let a = (i as f32 / 4.0) * 0.9;
                            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
                        })
                        .collect();
                    painter.add(Shape::line(pts, Stroke::new(width.max(s * 0.07), color)));
                }
            }
        }
        TransportIcon::Close => {
            let r = s * 0.28;
            painter.line_segment([c + vec2(-r, -r), c + vec2(r, r)], stroke);
            painter.line_segment([c + vec2(r, -r), c + vec2(-r, r)], stroke);
        }
    }
}

fn tint(c: Rgba, opacity: f32) -> Color32 {
    let [r, g, b, a] = c.to_f32();
    let alpha = (a * opacity.clamp(0.0, 1.0) * 255.0)
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
        alpha,
    )
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Paints the overlay card background with the theme's overlay effects.
fn draw_card(painter: &Painter, full: Rect, theme: &Theme, opacity: f32, radius: f32) {
    let card = full.shrink(7.0);
    let radius = if theme.overlay.pixel_frame {
        3.0
    } else {
        radius.clamp(10.0, 32.0)
    };

    if theme.overlay.glow {
        for i in (1..=8).rev() {
            let spread = i as f32 * 1.8;
            painter.rect_filled(
                card.expand(spread),
                radius + spread,
                tint(theme.accent, opacity * 0.042),
            );
        }
    }

    let bg_alpha = if theme.overlay.blur { 0.62 } else { 0.94 };
    painter.rect_filled(card, radius, tint(theme.panel_bg, opacity * bg_alpha));

    if theme.overlay.blur {
        // Frosted glass: soft top sheen plus a brighter inner rim.
        let top = Rect::from_min_max(
            card.min,
            pos2(card.max.x, card.min.y + card.height() * 0.46),
        );
        painter.rect_filled(top, radius, tint(theme.window_bg_alt, opacity * 0.30));
        let sheen = Rect::from_min_max(
            pos2(card.left() + 10.0, card.top() + 1.5),
            pos2(card.right() - 10.0, card.top() + 16.0),
        );
        painter.rect_filled(sheen, radius * 0.5, tint(theme.text, opacity * 0.055));
        painter.rect_stroke(
            card.shrink(1.5),
            radius - 1.5,
            Stroke::new(1.0_f32, tint(theme.text, opacity * 0.13)),
            StrokeKind::Inside,
        );
    }

    if theme.overlay.neon {
        painter.rect_stroke(
            card.expand(6.0),
            radius + 6.0,
            Stroke::new(7.0_f32, tint(theme.accent, opacity * 0.13)),
            StrokeKind::Inside,
        );
        painter.rect_stroke(
            card.expand(2.0),
            radius + 2.0,
            Stroke::new(4.0_f32, tint(theme.accent, opacity * 0.40)),
            StrokeKind::Inside,
        );
        painter.rect_stroke(
            card,
            radius,
            Stroke::new(1.8_f32, tint(theme.accent, opacity)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            card,
            radius,
            Stroke::new(1.0_f32, tint(theme.border, opacity * 0.9)),
            StrokeKind::Inside,
        );
    }

    if theme.overlay.pixel_frame {
        let px = 4.0;
        let color = tint(theme.accent, opacity);
        let c = card.shrink(3.0);
        for i in 0..3 {
            let off = i as f32 * px;
            for (x, y) in [
                (c.min.x + off, c.min.y),
                (c.min.x, c.min.y + off),
                (c.max.x - off - px, c.min.y),
                (c.max.x - px, c.min.y + off),
                (c.min.x + off, c.max.y - px),
                (c.min.x, c.max.y - off - px),
                (c.max.x - off - px, c.max.y - px),
                (c.max.x - px, c.max.y - off - px),
            ] {
                painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(px, px)), 0.0, color);
            }
        }
    }
}

fn cover_uv(screen: egui::Vec2, image: egui::Vec2) -> Rect {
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

/// Top-center position of the overlay for a monitor of the given logical size.
fn pinned_position(monitor: egui::Vec2) -> Option<[f32; 2]> {
    (monitor.x > COMPACT_SIZE[0] && monitor.y > COMPACT_SIZE[1])
        .then(|| [((monitor.x - COMPACT_SIZE[0]) * 0.5).max(0.0), TOP_MARGIN])
}

/// Draws the overlay window if `visible`; must be called from the main update.
pub fn show(ctx: &egui::Context, shared: &Arc<OverlayShared>, actions: &Sender<OverlayAction>) {
    let config = shared.config.lock().map(|c| c.clone()).unwrap_or_default();
    if !config.visible {
        // Forget the anchor so the next show re-anchors a fresh window.
        *shared.pin_anchor.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *shared.pin_seen.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let monitor = ctx.input(|i| i.viewport().monitor_size);
    let Some(position) = monitor.and_then(pinned_position) else {
        // Defer creation until the monitor size is known so the first
        // placement is already the top-center anchor.
        ctx.request_repaint();
        return;
    };
    let size = COMPACT_SIZE;
    let builder = ViewportBuilder::default()
        .with_title("Music Player Overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_taskbar(false)
        // Never steal keyboard focus from a game when the overlay appears.
        .with_active(false)
        .with_resizable(false)
        .with_inner_size(size)
        .with_position(pos2(position[0], position[1]))
        .with_mouse_passthrough(config.click_through);
    let shared = Arc::clone(shared);
    let actions = actions.clone();
    ctx.show_viewport_deferred(viewport_id(), builder, move |ctx, _class| {
        draw_overlay(ctx, &shared, &actions);
        let playing = shared
            .model
            .lock()
            .map(|m| m.playing && m.has_track)
            .unwrap_or(false);
        let interval = if playing {
            PLAYING_REDRAW_INTERVAL
        } else {
            REDRAW_INTERVAL
        };
        ctx.request_repaint_after(interval);
    });
}

fn draw_overlay(ctx: &egui::Context, shared: &OverlayShared, actions: &Sender<OverlayAction>) {
    let theme = shared.theme.lock().map(|t| t.clone()).unwrap_or_default();
    let config = shared.config.lock().map(|c| c.clone()).unwrap_or_default();
    let model = shared.model.lock().map(|m| m.clone()).unwrap_or_default();
    let opacity = config.opacity;

    // Glue the window to the top-center of the primary monitor. The window
    // manager may clamp the very first placement to the work area (below a
    // top panel), so wait for the initial position to settle and remember it
    // as the anchor; any later drift is snapped back to that anchor.
    if let (Some(monitor), Some(outer)) = (
        ctx.input(|i| i.viewport().monitor_size),
        ctx.input(|i| i.viewport().outer_rect),
    ) {
        let actual = [outer.min.x, outer.min.y];
        let centered_x = ((monitor.x - COMPACT_SIZE[0]) * 0.5).max(0.0);
        let anchor = *shared.pin_anchor.lock().unwrap_or_else(|e| e.into_inner());
        let mut command = None;
        if let Some(anchor) = anchor {
            if (actual[0] - anchor[0]).abs() > 1.0 || (actual[1] - anchor[1]).abs() > 1.0 {
                command = Some(anchor);
            }
        } else {
            let mut seen = shared.pin_seen.lock().unwrap_or_else(|e| e.into_inner());
            let settled = match *seen {
                Some((at, prev))
                    if (prev[0] - actual[0]).abs() <= 0.75
                        && (prev[1] - actual[1]).abs() <= 0.75 =>
                {
                    at.elapsed() >= PIN_SETTLE
                }
                _ => false,
            };
            if settled {
                let mut target = actual;
                if (target[0] - centered_x).abs() > 1.0 {
                    // Still off-center: nudge horizontally and wait again.
                    target[0] = centered_x;
                    command = Some(target);
                    *seen = Some((Instant::now(), actual));
                } else {
                    *shared.pin_anchor.lock().unwrap_or_else(|e| e.into_inner()) = Some(actual);
                    *seen = None;
                }
            } else {
                match *seen {
                    Some((_, prev))
                        if (prev[0] - actual[0]).abs() <= 0.75
                            && (prev[1] - actual[1]).abs() <= 0.75 => {}
                    _ => *seen = Some((Instant::now(), actual)),
                }
            }
        }
        if let Some(target) = command {
            let mut last = shared
                .pin_last_cmd
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let retry = last.is_none_or(|at| at.elapsed() >= PIN_RETRY);
            if retry {
                *last = Some(Instant::now());
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(target[0], target[1])));
            }
        }
    }

    if ctx.input(|i| i.viewport().close_requested()) {
        let _ = actions.send(OverlayAction::Close);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
        compact_ui(ui, &theme, &model, opacity, actions, ctx, shared);
    });
}

fn send_action(actions: &Sender<OverlayAction>, ctx: &egui::Context, action: OverlayAction) {
    let _ = actions.send(action);
    ctx.request_repaint_of(ViewportId::ROOT);
}

#[allow(clippy::too_many_arguments)]
fn paint_disc(
    ui: &mut Ui,
    painter: &Painter,
    rect: Rect,
    id: &str,
    fill: Color32,
    stroke: Option<Stroke>,
    icon: TransportIcon,
    icon_color: Color32,
    enabled: bool,
    theme: &Theme,
    opacity: f32,
    primary: bool,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, ui.id().with(id), sense);
    let hovered = resp.hovered() && enabled;
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.5;
    let pixel = theme.overlay.pixel_frame;
    let shape_radius = if pixel { 3.0 } else { radius };
    let disc = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));

    // Effect halos behind the disc (painted before the disc itself).
    let weight = if primary {
        1.0
    } else if hovered {
        0.55
    } else {
        0.0
    };
    if theme.overlay.glow && weight > 0.0 {
        for (spread, factor) in [(9.0, 0.25), (6.0, 0.45), (3.0, 0.7)] {
            let halo_color = tint(theme.accent, opacity * 0.20 * weight * factor);
            let halo = disc.expand(spread);
            if pixel {
                painter.rect_filled(halo, shape_radius + spread, halo_color);
            } else {
                painter.circle_filled(center, radius + spread, halo_color);
            }
        }
    }
    if theme.overlay.neon {
        let halo = disc.expand(3.5);
        if pixel {
            painter.rect_stroke(
                halo,
                shape_radius + 3.5,
                Stroke::new(4.5_f32, tint(theme.accent, opacity * 0.30)),
                StrokeKind::Inside,
            );
        } else {
            painter.circle_stroke(
                center,
                radius + 3.5,
                Stroke::new(4.5_f32, tint(theme.accent, opacity * 0.30)),
            );
        }
    }
    if hovered {
        let halo_color = with_alpha(icon_color, 0.12);
        if pixel {
            painter.rect_filled(disc.expand(3.0), shape_radius + 3.0, halo_color);
        } else {
            painter.circle_filled(center, radius + 3.0, halo_color);
        }
    }
    if pixel {
        painter.rect_filled(disc, shape_radius, fill);
        if let Some(stroke) = stroke {
            painter.rect_stroke(disc, shape_radius, stroke, StrokeKind::Inside);
        }
        // Stepped corner brackets on the disc.
        let accent = tint(theme.accent, opacity);
        let px = 2.0;
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            let top_x = if sx > 0.0 {
                disc.left()
            } else {
                disc.right() - 3.0 * px
            };
            let top_y = if sy > 0.0 {
                disc.top()
            } else {
                disc.bottom() - px
            };
            let side_x = if sx > 0.0 {
                disc.left()
            } else {
                disc.right() - px
            };
            let side_y = if sy > 0.0 {
                disc.top()
            } else {
                disc.bottom() - 3.0 * px
            };
            painter.rect_filled(
                Rect::from_min_size(pos2(top_x, top_y), vec2(3.0 * px, px)),
                0.0,
                accent,
            );
            painter.rect_filled(
                Rect::from_min_size(pos2(side_x, side_y), vec2(px, 3.0 * px)),
                0.0,
                accent,
            );
        }
    } else {
        painter.circle_filled(center, radius, fill);
        if let Some(stroke) = stroke {
            painter.circle_stroke(center, radius, stroke);
        }
    }
    if theme.overlay.neon {
        if pixel {
            painter.rect_stroke(
                disc,
                shape_radius,
                Stroke::new(1.6_f32, tint(theme.accent, opacity * (0.45 + 0.5 * weight))),
                StrokeKind::Inside,
            );
        } else {
            painter.circle_stroke(
                center,
                radius,
                Stroke::new(1.6_f32, tint(theme.accent, opacity * (0.45 + 0.5 * weight))),
            );
        }
    }
    draw_transport_icon(painter, rect.shrink(rect.width() * 0.28), icon, icon_color);
    resp.clicked() && enabled
}

fn paint_cover(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    texture: Option<&TextureHandle>,
    theme: &Theme,
    opacity: f32,
) {
    // Fallback tile: theme background with a music note.
    painter.rect_filled(rect, radius, tint(theme.widget_bg, opacity));
    if let Some(texture) = texture {
        let uv = cover_uv(rect.size(), texture.size_vec2());
        let mut mesh = egui::Mesh::with_texture(texture.id());
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        painter.add(Shape::mesh(mesh));
    } else {
        let c = rect.center();
        let s = rect.width() * 0.42;
        let color = tint(theme.accent, opacity * 0.85);
        painter.circle_filled(c + vec2(-s * 0.28, s * 0.30), s * 0.20, color);
        painter.circle_filled(c + vec2(s * 0.28, s * 0.20), s * 0.20, color);
        painter.line_segment(
            [
                c + vec2(-s * 0.08, s * 0.30),
                c + vec2(-s * 0.08, -s * 0.38),
            ],
            Stroke::new((s * 0.10).max(1.5), color),
        );
        painter.line_segment(
            [c + vec2(s * 0.48, s * 0.20), c + vec2(s * 0.48, -s * 0.48)],
            Stroke::new((s * 0.10).max(1.5), color),
        );
        painter.line_segment(
            [
                c + vec2(-s * 0.08, -s * 0.38),
                c + vec2(s * 0.48, -s * 0.48),
            ],
            Stroke::new((s * 0.10).max(1.5), color),
        );
    }
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, tint(theme.text, opacity * 0.16)),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn compact_ui(
    ui: &mut Ui,
    theme: &Theme,
    model: &OverlayModel,
    opacity: f32,
    actions: &Sender<OverlayAction>,
    ctx: &egui::Context,
    shared: &OverlayShared,
) {
    let full = ui.max_rect();
    let painter = ui.painter().clone();
    draw_card(&painter, full, theme, opacity, 24.0);

    let card = full.shrink(7.0);
    let content = card.shrink2(vec2(12.0, 9.0));
    let text = tint(theme.text, opacity);
    let muted = tint(theme.text_muted, opacity);
    let accent = tint(theme.accent, opacity);
    let on_accent = tint(theme.on_accent, opacity);
    let has_track = model.has_track;

    // Cover thumbnail.
    let cover_rect = Rect::from_min_size(content.min + vec2(0.0, 2.0), vec2(36.0, 36.0));
    paint_cover(
        &painter,
        cover_rect,
        if theme.overlay.pixel_frame { 2.0 } else { 9.0 },
        shared.cover_texture().as_ref(),
        theme,
        opacity,
    );

    // Text block leaves room for the controls on the right.
    let controls_left = content.right() - 130.0;
    let title = if has_track && !model.title.is_empty() {
        model.title.as_str()
    } else {
        "Ничего не играет"
    };
    let artist = if has_track && !model.artist.is_empty() {
        model.artist.as_str()
    } else {
        "—"
    };
    let text_x = cover_rect.right() + 10.0;
    let text_w = (controls_left - text_x).max(40.0);
    let title_rect = Rect::from_min_size(pos2(text_x, content.top() + 1.0), vec2(text_w, 19.0));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .color(text)
                        .font(FontId::proportional(13.5))
                        .strong(),
                )
                .truncate(),
            );
        },
    );
    let artist_rect = Rect::from_min_size(pos2(text_x, content.top() + 19.0), vec2(text_w, 16.0));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(artist_rect)
            .layout(Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(artist)
                        .color(muted)
                        .font(FontId::proportional(11.0)),
                )
                .truncate(),
            );
        },
    );

    // Thin clickable progress line at the bottom.
    let frac = if model.duration > 0.0 {
        (model.position / model.duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let line = Rect::from_min_max(
        pos2(text_x, content.bottom() - 5.0),
        pos2(controls_left, content.bottom() - 2.0),
    );
    let line_resp = ui.interact(
        line.expand2(vec2(0.0, 4.0)),
        ui.id().with("overlay-progress"),
        if has_track && model.duration > 0.0 {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let line_radius = if theme.overlay.pixel_frame { 0.5 } else { 1.5 };
    painter.rect_filled(line, line_radius, tint(theme.progress_track, opacity));
    if frac > 0.0 {
        painter.rect_filled(
            Rect::from_min_size(line.min, vec2(line.width() * frac, line.height())),
            line_radius,
            accent,
        );
    }
    if theme.overlay.neon {
        painter.rect_stroke(
            line.expand(1.5),
            line_radius + 1.5,
            Stroke::new(1.0_f32, tint(theme.accent, opacity * 0.35)),
            StrokeKind::Inside,
        );
    }
    if has_track && model.duration > 0.0 && (line_resp.clicked() || line_resp.dragged()) {
        if let Some(pos) = line_resp.interact_pointer_pos() {
            let seek = ((pos.x - line.left()) / line.width().max(1.0)).clamp(0.0, 1.0);
            send_action(
                actions,
                ctx,
                OverlayAction::Seek(f64::from(seek) * model.duration),
            );
        }
    }

    // Right-hand controls: prev, play, next, close.
    let cy = content.center().y;
    let close_rect = Rect::from_center_size(pos2(controls_left + 11.0, cy), vec2(22.0, 22.0));
    let prev_rect = Rect::from_center_size(pos2(controls_left + 40.0, cy), vec2(26.0, 26.0));
    let play_rect = Rect::from_center_size(pos2(controls_left + 76.0, cy), vec2(34.0, 34.0));
    let next_rect = Rect::from_center_size(pos2(controls_left + 112.0, cy), vec2(26.0, 26.0));

    if paint_disc(
        ui,
        &painter,
        prev_rect,
        "overlay-prev",
        Color32::TRANSPARENT,
        None,
        TransportIcon::Prev,
        if has_track { text } else { muted },
        has_track,
        theme,
        opacity,
        false,
    ) {
        send_action(actions, ctx, OverlayAction::Prev);
    }
    if paint_disc(
        ui,
        &painter,
        play_rect,
        "overlay-play",
        accent,
        None,
        if model.playing {
            TransportIcon::Pause
        } else {
            TransportIcon::Play
        },
        on_accent,
        true,
        theme,
        opacity,
        true,
    ) {
        send_action(actions, ctx, OverlayAction::TogglePlay);
    }
    if paint_disc(
        ui,
        &painter,
        next_rect,
        "overlay-next",
        Color32::TRANSPARENT,
        None,
        TransportIcon::Next,
        if has_track { text } else { muted },
        has_track,
        theme,
        opacity,
        false,
    ) {
        send_action(actions, ctx, OverlayAction::Next);
    }

    let close_resp = ui.interact(close_rect, ui.id().with("overlay-close"), Sense::click());
    if close_resp.hovered() {
        if theme.overlay.pixel_frame {
            painter.rect_filled(close_rect, 2.0, with_alpha(muted, 0.18));
            painter.rect_stroke(
                close_rect,
                2.0,
                Stroke::new(1.0_f32, tint(theme.accent, opacity * 0.6)),
                StrokeKind::Inside,
            );
        } else {
            painter.circle_filled(close_rect.center(), 11.0, with_alpha(muted, 0.18));
        }
    }
    draw_transport_icon(
        &painter,
        close_rect.shrink(4.0),
        TransportIcon::Close,
        if close_resp.hovered() { text } else { muted },
    );
    if close_resp.clicked() {
        send_action(actions, ctx, OverlayAction::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_and_sizes_are_stable() {
        assert_eq!(
            viewport_id(),
            ViewportId::from_hash_of("music-player-overlay")
        );
        assert_eq!(COMPACT_SIZE, [420.0, 68.0]);
        assert_eq!(REDRAW_INTERVAL, Duration::from_secs(1));
        let config = OverlayConfig::default();
        assert!(!config.click_through, "click-through is off by default");
    }

    #[test]
    fn pinned_position_is_top_center() {
        assert_eq!(
            pinned_position(vec2(1520.0, 860.0)),
            Some([(1520.0 - 420.0) * 0.5, TOP_MARGIN])
        );
        assert_eq!(pinned_position(vec2(300.0, 200.0)), None);
    }

    #[test]
    fn shared_state_is_shared() {
        let shared = OverlayShared::new(
            Theme::default(),
            OverlayConfig::default(),
            OverlayModel::default(),
        );
        let clone = Arc::clone(&shared);
        let model = OverlayModel {
            title: "Track".into(),
            ..OverlayModel::default()
        };
        clone.set_model(model);
        assert_eq!(shared.model.lock().unwrap().title, "Track");
    }

    #[test]
    fn tint_applies_opacity() {
        let c = tint(Rgba::rgb(255, 0, 0), 0.5);
        assert_eq!(c.a(), 128);
        assert_eq!(c.r(), Color32::from_rgba_unmultiplied(255, 0, 0, 128).r());
        assert_eq!(
            tint(Rgba::rgb(10, 20, 30), 1.0),
            Color32::from_rgb(10, 20, 30)
        );
    }
}
