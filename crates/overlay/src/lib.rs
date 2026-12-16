//! Frameless, transparent, always-on-top overlay viewport.
//!
//! The overlay is a second viewport of the same process
//! (`Context::show_viewport_deferred`), sharing state with the main window
//! through [`OverlayShared`]. It redraws once per second (plus on input
//! events), so it does not burn CPU/GPU while games are running.
//!
//! Theme-driven card effects: glow, blur (frosted), neon and a pixel frame.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{
    pos2, vec2, Align, Align2, CentralPanel, Color32, FontId, Frame, Layout, Painter, Pos2, Rect,
    RichText, Sense, Shape, Slider, Stroke, StrokeKind, Ui, UiBuilder, ViewportBuilder,
    ViewportCommand, ViewportId, WindowLevel,
};
use mp_theme::{Rgba, Theme};

/// Hash key of the overlay viewport id.
pub const VIEWPORT_KEY: &str = "music-player-overlay";
/// Size of the overlay window: width, height (points).
pub const OVERLAY_SIZE: [f32; 2] = [360.0, 138.0];
/// The overlay repaints at most this often.
pub const REDRAW_INTERVAL: Duration = Duration::from_secs(1);

/// Returns the overlay [`ViewportId`].
pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of(VIEWPORT_KEY)
}

/// Lyric line shown in the overlay.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricView {
    /// Line text.
    pub text: String,
    /// Karaoke fill fraction, `0.0..=1.0` of the line width.
    pub fill: f32,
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
    pub lyric: Option<LyricView>,
}

/// Overlay configuration shared with the main window.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayConfig {
    pub visible: bool,
    /// When enabled, all mouse input passes through the overlay to windows below.
    pub click_through: bool,
    /// Outer top-left position of the overlay window.
    pub position: Option<[f32; 2]>,
    /// Card opacity, `0.3..=1.0`.
    pub opacity: f32,
    /// Show the lyrics line inside the overlay.
    pub show_lyrics: bool,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            visible: false,
            click_through: false,
            position: None,
            opacity: 0.92,
            show_lyrics: true,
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
    /// User closed the overlay window.
    Close,
    /// The overlay window was moved (outer top-left, points).
    Moved([f32; 2]),
}

/// State shared between the main window and the overlay viewport.
pub struct OverlayShared {
    pub model: Mutex<OverlayModel>,
    pub theme: Mutex<Theme>,
    pub config: Mutex<OverlayConfig>,
    last_outer: Mutex<Option<[f32; 2]>>,
}

impl OverlayShared {
    pub fn new(theme: Theme, config: OverlayConfig, model: OverlayModel) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            theme: Mutex::new(theme),
            config: Mutex::new(config),
            last_outer: Mutex::new(None),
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
            // Speaker body.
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
                // Two sound arcs to the right of the speaker.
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
    let alpha = (a * opacity.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
        alpha,
    )
}

/// Paints the overlay card background with the theme's overlay effects.
fn draw_card(painter: &Painter, full: Rect, theme: &Theme, opacity: f32) {
    let card = full.shrink(6.0);
    let radius = theme.radius.clamp(4.0, 24.0);

    if theme.overlay.glow {
        for i in (1..=5).rev() {
            let spread = i as f32 * 1.8;
            painter.rect_filled(
                card.expand(spread),
                radius + spread,
                tint(theme.accent, opacity * 0.055),
            );
        }
    }

    let bg_alpha = if theme.overlay.blur { 0.66 } else { 0.94 };
    painter.rect_filled(card, radius, tint(theme.panel_bg, opacity * bg_alpha));

    if theme.overlay.blur {
        // Frosted glass approximation: lighter sheen on the top half and a
        // soft inner vignette instead of a real backdrop blur.
        let top = Rect::from_min_max(card.min, pos2(card.max.x, card.min.y + card.height() * 0.45));
        painter.rect_filled(top, radius, tint(theme.window_bg_alt, opacity * 0.35));
        painter.rect_filled(card.shrink(1.0), radius - 1.0, tint(theme.panel_bg, opacity * 0.35));
    }

    if theme.overlay.neon {
        painter.rect_stroke(
            card.expand(2.0),
            radius + 2.0,
            Stroke::new(4.0_f32, tint(theme.accent, opacity * 0.35)),
            StrokeKind::Outside,
        );
        painter.rect_stroke(
            card,
            radius,
            Stroke::new(1.5_f32, tint(theme.accent, opacity)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            card,
            radius,
            Stroke::new(1.0_f32, tint(theme.border, opacity)),
            StrokeKind::Inside,
        );
    }

    if theme.overlay.pixel_frame {
        // Staircase pixel corners drawn with rect_filled.
        let px = 4.0;
        let color = tint(theme.accent, opacity);
        let c = card.shrink(3.0);
        for i in 0..3 {
            let off = i as f32 * px;
            // top-left
            painter.rect_filled(Rect::from_min_size(pos2(c.min.x + off, c.min.y), vec2(px, px)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(pos2(c.min.x, c.min.y + off), vec2(px, px)), 0.0, color);
            // top-right
            painter.rect_filled(Rect::from_min_size(pos2(c.max.x - off - px, c.min.y), vec2(px, px)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(pos2(c.max.x - px, c.min.y + off), vec2(px, px)), 0.0, color);
            // bottom-left
            painter.rect_filled(Rect::from_min_size(pos2(c.min.x + off, c.max.y - px), vec2(px, px)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(pos2(c.min.x, c.max.y - off - px), vec2(px, px)), 0.0, color);
            // bottom-right
            painter.rect_filled(Rect::from_min_size(pos2(c.max.x - off - px, c.max.y - px), vec2(px, px)), 0.0, color);
            painter.rect_filled(Rect::from_min_size(pos2(c.max.x - px, c.max.y - off - px), vec2(px, px)), 0.0, color);
        }
    }
}

/// Draws one clipped karaoke line centered in `rect`.
pub fn draw_karaoke_line(ui: &Ui, rect: Rect, text: &str, fill: f32, font: FontId, base: Color32, accent: Color32) {
    let painter = ui.painter().with_clip_rect(rect);
    let base_galley = painter.layout_no_wrap(text.to_string(), font.clone(), base);
    let width = base_galley.size().x;
    let pos = pos2(rect.center().x - width / 2.0, rect.center().y - base_galley.size().y / 2.0);
    painter.galley(pos, base_galley, base);
    let fill_w = fill.clamp(0.0, 1.0) * width;
    if fill_w > 0.5 {
        let clip = Rect::from_min_size(pos, vec2(fill_w, rect.height())).intersect(rect);
        if clip.width() > 0.0 {
            let accent_painter = painter.with_clip_rect(clip);
            let accent_galley = accent_painter.layout_no_wrap(text.to_string(), font, accent);
            accent_painter.galley(pos, accent_galley, accent);
        }
    }
}

fn format_time(secs: f64) -> String {
    let secs = secs.max(0.0);
    let total = secs as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Draws the overlay window if `visible`; must be called from the main update.
pub fn show(ctx: &egui::Context, shared: &Arc<OverlayShared>, actions: &Sender<OverlayAction>) {
    let config = shared
        .config
        .lock()
        .map(|c| c.clone())
        .unwrap_or_default();
    if !config.visible {
        return;
    }
    let mut builder = ViewportBuilder::default()
        .with_title("Music Player Overlay")
        .with_decorations(false)
        .with_transparent(true)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_taskbar(false)
        // Never steal keyboard focus from a game when the overlay appears.
        .with_active(false)
        .with_resizable(false)
        .with_inner_size(OVERLAY_SIZE)
        .with_min_inner_size(OVERLAY_SIZE)
        .with_mouse_passthrough(config.click_through);
    if let Some([x, y]) = config.position {
        builder = builder.with_position(pos2(x, y));
    }
    let shared = Arc::clone(shared);
    let actions = actions.clone();
    ctx.show_viewport_deferred(viewport_id(), builder, move |ctx, _class| {
        draw_overlay(ctx, &shared, &actions);
        // Requirement: repaint once per second, not every frame.
        ctx.request_repaint_after(REDRAW_INTERVAL);
    });
}

fn draw_overlay(ctx: &egui::Context, shared: &OverlayShared, actions: &Sender<OverlayAction>) {
    let theme = shared.theme.lock().map(|t| t.clone()).unwrap_or_default();
    let model = shared.model.lock().map(|m| m.clone()).unwrap_or_default();
    let opacity = shared.config.lock().map(|c| c.opacity).unwrap_or(1.0);

    // Track the window position so the app can persist it.
    let outer = ctx.input(|i| i.viewport().outer_rect);
    if let Some(outer) = outer {
        let now = [outer.min.x, outer.min.y];
        let moved = {
            let mut last = shared.last_outer.lock().unwrap_or_else(|e| e.into_inner());
            match *last {
                Some(prev) if (prev[0] - now[0]).abs() > 0.5 || (prev[1] - now[1]).abs() > 0.5 => {
                    *last = Some(now);
                    true
                }
                None => {
                    *last = Some(now);
                    false
                }
                _ => false,
            }
        };
        if moved {
            let _ = actions.send(OverlayAction::Moved(now));
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }
    if ctx.input(|i| i.viewport().close_requested()) {
        let _ = actions.send(OverlayAction::Close);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    CentralPanel::default()
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            overlay_ui(ui, &theme, &model, opacity, actions, ctx);
        });
}

fn overlay_ui(
    ui: &mut Ui,
    theme: &Theme,
    model: &OverlayModel,
    opacity: f32,
    actions: &Sender<OverlayAction>,
    ctx: &egui::Context,
) {
    let full = ui.max_rect();
    let painter = ui.painter().clone();
    draw_card(&painter, full, theme, opacity);

    let card = full.shrink(6.0);
    let content = card.shrink2(vec2(14.0, 9.0));
    let x0 = content.min.x;
    let width = content.width();
    let text = tint(theme.text, opacity);
    let muted = tint(theme.text_muted, opacity);
    let accent = tint(theme.accent, opacity);
    let y = content.min.y;

    let bg = tint(theme.widget_bg, opacity);
    let hover_bg = tint(theme.widget_hover, opacity);

    // --- Title row (drag handle) ---
    let title_rect = Rect::from_min_size(pos2(x0, y), vec2(width - 22.0, 19.0));
    let drag = ui.interact(title_rect, ui.id().with("overlay-drag"), Sense::click_and_drag());
    if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let title = if model.has_track && !model.title.is_empty() {
        model.title.as_str()
    } else {
        "Ничего не играет"
    };
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(RichText::new(title).color(text).font(FontId::proportional(15.0)))
                    .truncate(),
            );
        },
    );

    // Close button.
    let close_rect = Rect::from_min_size(pos2(content.max.x - 18.0, y), vec2(18.0, 18.0));
    let close = ui.interact(close_rect, ui.id().with("overlay-close"), Sense::click());
    if close.hovered() {
        painter.rect_filled(close_rect, 4.0, hover_bg);
    }
    draw_transport_icon(&painter, close_rect.shrink(2.0), TransportIcon::Close, muted);
    if close.clicked() {
        let _ = actions.send(OverlayAction::Close);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    // --- Artist + time ---
    let artist_y = y + 20.0;
    let time_text = if model.has_track && model.duration > 0.0 {
        format!("{} / {}", format_time(model.position), format_time(model.duration))
    } else {
        String::new()
    };
    let time_w = 78.0;
    let artist_rect = Rect::from_min_size(pos2(x0, artist_y), vec2(width - time_w, 15.0));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(artist_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            let artist = if model.artist.is_empty() { "—" } else { model.artist.as_str() };
            ui.add(egui::Label::new(RichText::new(artist).color(muted).font(FontId::proportional(12.0))).truncate());
        },
    );
    painter.text(
        pos2(content.max.x, artist_y + 7.5),
        Align2::RIGHT_CENTER,
        time_text,
        FontId::proportional(11.0),
        muted,
    );

    // --- Lyric line ---
    let lyric_y = y + 37.0;
    let lyric_rect = Rect::from_min_size(pos2(x0, lyric_y), vec2(width, 17.0));
    if let Some(lyric) = &model.lyric {
        draw_karaoke_line(
            ui,
            lyric_rect,
            &lyric.text,
            lyric.fill,
            FontId::proportional(13.0),
            muted,
            accent,
        );
    }

    // --- Progress bar ---
    let bar_y = lyric_y + 21.0;
    let bar = Rect::from_min_size(pos2(x0, bar_y), vec2(width, 4.0));
    painter.rect_filled(bar, 2.0, tint(theme.progress_track, opacity));
    let frac = if model.duration > 0.0 {
        (model.position / model.duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    if frac > 0.0 {
        let fill = Rect::from_min_size(bar.min, vec2((bar.width() * frac).max(2.0), bar.height()));
        painter.rect_filled(fill, 2.0, accent);
    }

    // --- Controls ---
    let ctrl_y = bar_y + 10.0;
    let btn = |i: usize| -> Rect {
        Rect::from_min_size(pos2(x0 + i as f32 * 29.0, ctrl_y), vec2(26.0, 26.0))
    };
    let buttons = [
        (TransportIcon::Prev, OverlayAction::Prev),
        (
            if model.playing { TransportIcon::Pause } else { TransportIcon::Play },
            OverlayAction::TogglePlay,
        ),
        (TransportIcon::Next, OverlayAction::Next),
    ];
    for (i, (icon, action)) in buttons.iter().enumerate() {
        let r = btn(i);
        let resp = ui.interact(r, ui.id().with(("overlay-btn", i)), Sense::click());
        let enabled = model.has_track || matches!(action, OverlayAction::TogglePlay);
        let fill = if resp.hovered() && enabled {
            hover_bg
        } else {
            bg
        };
        painter.rect_filled(r, 6.0, fill);
        let icon_color = if enabled { text } else { muted };
        draw_transport_icon(&painter, r.shrink(5.0), *icon, icon_color);
        if resp.clicked() && enabled {
            let _ = actions.send(action.clone());
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    // Mute button + volume slider.
    let mute_rect = btn(3);
    let mute_resp = ui.interact(mute_rect, ui.id().with("overlay-mute"), Sense::click());
    let mute_icon = if model.muted { TransportIcon::Mute } else { TransportIcon::Volume };
    painter.rect_filled(mute_rect, 6.0, if mute_resp.hovered() { hover_bg } else { bg });
    draw_transport_icon(&painter, mute_rect.shrink(4.0), mute_icon, text);
    if mute_resp.clicked() {
        let _ = actions.send(OverlayAction::ToggleMute);
        ctx.request_repaint_of(ViewportId::ROOT);
    }

    let slider_x = x0 + 4.0 * 29.0 + 4.0;
    let slider_rect = Rect::from_min_size(pos2(slider_x, ctrl_y), vec2((content.max.x - slider_x).max(10.0), 26.0));
    let mut volume = model.volume.clamp(0.0, 1.0);
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(slider_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().slider_width = (slider_rect.width() - 12.0).clamp(40.0, 140.0);
            let resp = ui.add(Slider::new(&mut volume, 0.0..=1.0).show_value(false));
            if resp.changed() {
                let _ = actions.send(OverlayAction::Volume(volume));
                ctx.request_repaint_of(ViewportId::ROOT);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_and_sizes_are_stable() {
        assert_eq!(viewport_id(), ViewportId::from_hash_of("music-player-overlay"));
        assert_eq!(OVERLAY_SIZE, [360.0, 138.0]);
        assert_eq!(REDRAW_INTERVAL, Duration::from_secs(1));
        assert!(!OverlayConfig::default().click_through, "click-through is off by default");
    }

    #[test]
    fn shared_state_is_shared() {
        let shared = OverlayShared::new(Theme::default(), OverlayConfig::default(), OverlayModel::default());
        let clone = Arc::clone(&shared);
        let model = OverlayModel {
            title: "Track".into(),
            ..OverlayModel::default()
        };
        clone.set_model(model);
        assert_eq!(shared.model.lock().unwrap().title, "Track");
    }

    #[test]
    fn time_formatting() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(65.9), "1:05");
        assert_eq!(format_time(-3.0), "0:00");
    }

    #[test]
    fn tint_applies_opacity() {
        let c = tint(Rgba::rgb(255, 0, 0), 0.5);
        assert_eq!(c.a(), 128);
        assert_eq!(
            c.r(),
            Color32::from_rgba_unmultiplied(255, 0, 0, 128).r()
        );
        assert_eq!(tint(Rgba::rgb(10, 20, 30), 1.0), Color32::from_rgb(10, 20, 30));
    }
}
