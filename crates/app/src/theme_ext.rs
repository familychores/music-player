//! Conversions from `mp-theme` colors to egui colors and `Visuals`.

use egui::style::{Selection, WidgetVisuals};
use egui::{Color32, Context, CornerRadius, Stroke, ThemePreference, Visuals};
use mp_theme::{Rgba, Theme};

/// Converts a theme color to egui.
pub fn c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Converts a theme color and multiplies its alpha by `opacity`.
pub fn c32a(c: Rgba, opacity: f32) -> Color32 {
    let alpha = (f32::from(c.a) * opacity.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, alpha)
}

/// Relative luminance of a color (`0.0` black .. `1.0` white).
pub fn luminance(c: Rgba) -> f32 {
    (0.2126 * f32::from(c.r) + 0.7152 * f32::from(c.g) + 0.0722 * f32::from(c.b)) / 255.0
}

/// Whether the theme is a dark theme (dark window background).
pub fn is_dark(theme: &Theme) -> bool {
    luminance(theme.window_bg) < 0.5
}

fn widget_visual(bg: Color32, border: Color32, fg: Color32, corner: CornerRadius) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0_f32, border),
        corner_radius: corner,
        fg_stroke: Stroke::new(1.0_f32, fg),
        expansion: 0.0,
    }
}

/// Builds egui visuals from a theme.
pub fn visuals_for(theme: &Theme) -> Visuals {
    let mut v = Visuals::dark();
    let base_radius = if theme.overlay.pixel_frame {
        2.0
    } else {
        theme.radius
    };
    let radius = CornerRadius::same(base_radius.round().clamp(0.0, 24.0) as u8);
    let text = c32(theme.text);
    let muted = c32(theme.text_muted);
    let accent = c32(theme.accent);
    let on_accent = c32(theme.on_accent);
    let border = c32(theme.border);

    v.dark_mode = is_dark(theme);
    v.override_text_color = Some(text);
    v.panel_fill = c32a(theme.window_bg, theme.opacity);
    v.window_fill = c32(theme.window_bg_alt);
    v.window_stroke = Stroke::new(1.0_f32, border);
    v.window_corner_radius = radius;
    v.menu_corner_radius = radius;
    v.extreme_bg_color = c32(theme.window_bg);
    v.faint_bg_color = c32(theme.widget_bg);
    v.code_bg_color = c32(theme.widget_bg);
    v.selection = Selection {
        bg_fill: c32(theme.selection),
        stroke: Stroke::new(1.0_f32, accent),
    };
    v.hyperlink_color = accent;
    v.warn_fg_color = Color32::from_rgb(0xFF, 0xC8, 0x57);
    v.error_fg_color = Color32::from_rgb(0xFF, 0x6B, 0x6B);
    v.window_shadow.color = Color32::from_black_alpha(90);

    v.widgets.noninteractive = widget_visual(c32(theme.panel_bg), border, text, radius);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text);
    v.widgets.inactive = widget_visual(c32(theme.widget_bg), border, text, radius);
    v.widgets.hovered = widget_visual(c32(theme.widget_hover), accent, text, radius);
    v.widgets.active = widget_visual(c32(theme.selection), accent, on_accent, radius);
    v.widgets.open = widget_visual(c32(theme.widget_hover), accent, text, radius);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, text);
    let _ = muted;
    v
}

/// Applies the theme to an egui context.
pub fn apply_theme(ctx: &Context, theme: &Theme) {
    let visuals = visuals_for(theme);
    let preference = if visuals.dark_mode {
        ThemePreference::Dark
    } else {
        ThemePreference::Light
    };
    // Both slots get the same visuals so an OS theme switch cannot break the look.
    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Light, visuals);
    ctx.set_theme(preference);
}
