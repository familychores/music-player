//! "Темы" tab: minimalist built-in themes, background editor (incl. GIF/JPEG/PNG) and TOML theme editor.

use egui::{
    pos2, vec2, Align2, FontId, Layout, Mesh, RichText, ScrollArea, Sense, Shape, Stroke, TextEdit,
    TextureHandle, Ui,
};
use mp_theme::{Background, BuiltinTheme, Rgba, Theme};

use crate::app::{MusicPlayerApp, ThemeSection};
use crate::background::BgKind;
use crate::theme_art;
use crate::theme_ext::{c32, c32a};
use crate::ui::{
    card, fx_radius, ghost_button, paint_fx, paint_icon, paint_pixel_corners, primary_button,
    segment_button, slider_row, toggle_tile, Icon,
};
use crate::weather::Weather;

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.label(
                RichText::new("Темы и фон")
                    .size(24.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Девять встроенных тем, включая «Вьетнамскую свинку» с настоящим фото и обычную тёмную, плюс свой фон PNG / JPEG / GIF и простой редактор своей темы.",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for section in ThemeSection::ALL {
                    if segment_button(ui, section.label(), app.theme_section == section, &theme)
                        .clicked()
                    {
                        app.theme_section = section;
                    }
                }
            });
            ui.add_space(12.0);
            match app.theme_section {
                ThemeSection::All => all_themes(app, ui, &theme),
                ThemeSection::Background => background_editor(app, ui, &theme),
                ThemeSection::Custom => custom_theme_editor(app, ui, &theme),
            }
        });
}

/// "Все темы" section: a uniform gallery of every built-in theme.
fn all_themes(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    if app.pig_preview.is_none() {
        app.pig_preview = theme_art::pig_preview_texture(ui.ctx());
    }
    let pig_texture = app.pig_preview.clone();
    let mut chosen: Option<BuiltinTheme> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Все темы · {}", BuiltinTheme::ALL.len()))
                .strong()
                .color(c32(theme.text)),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if app.theme_id == "custom" {
                ui.label(
                    RichText::new("сейчас: своя тема")
                        .small()
                        .color(c32(theme.accent)),
                );
            } else if let Some(active) = BuiltinTheme::ALL
                .iter()
                .find(|builtin| builtin.id() == app.theme_id)
            {
                ui.label(
                    RichText::new(format!("сейчас: {}", active.label()))
                        .small()
                        .color(c32(theme.accent)),
                );
            }
        });
    });
    ui.label(
        RichText::new(
            "Карточки одной высоты. У «Вьетнамской свинки» фото становится фоном окна; ваш собственный фон сохраняется при переключении остальных тем.",
        )
        .small()
        .color(c32(theme.text_muted)),
    );
    ui.add_space(10.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for builtin in BuiltinTheme::ALL {
            let texture = if builtin.has_artwork() {
                pig_texture.as_ref()
            } else {
                None
            };
            let active = app.theme_id == builtin.id();
            if theme_card(ui, builtin, active, texture).clicked() {
                chosen = Some(builtin);
            }
        }
    });

    if let Some(builtin) = chosen {
        app.select_builtin_theme(builtin);
    }
}

/// Fixed-size theme card: mini preview (procedural or photo) + label.
fn theme_card(
    ui: &mut Ui,
    builtin: BuiltinTheme,
    active: bool,
    photo: Option<&TextureHandle>,
) -> egui::Response {
    const CARD_W: f32 = 182.0;
    const CARD_H: f32 = 190.0;
    let palette = builtin.theme();
    let (rect, response) = ui.allocate_exact_size(vec2(CARD_W, CARD_H), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    painter.rect_filled(rect, 16.0, c32a(palette.window_bg, 0.94));
    let (stroke_w, stroke_color) = if active {
        (2.0_f32, c32(palette.accent))
    } else if hovered {
        (1.5_f32, c32a(palette.accent, 0.85))
    } else {
        (1.0_f32, c32a(palette.border, 0.85))
    };
    painter.rect_stroke(
        rect,
        16.0,
        Stroke::new(stroke_w, stroke_color),
        egui::StrokeKind::Inside,
    );

    let preview = egui::Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(CARD_W - 20.0, 86.0));
    if let Some(texture) = photo {
        let uv = crate::ui::cover_uv(preview.size(), texture.size_vec2());
        painter.image(texture.id(), preview, uv, egui::Color32::WHITE);
    } else {
        // Mini preview of the theme: gradient background, accent orb and a
        // glass card that mirrors the theme's own overlay effects.
        let fx = palette.overlay;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(preview.left_top(), c32(palette.window_bg));
        mesh.colored_vertex(preview.right_top(), c32(palette.window_bg_alt));
        mesh.colored_vertex(preview.left_bottom(), c32(palette.window_bg));
        mesh.colored_vertex(preview.right_bottom(), c32(palette.window_bg_alt));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        painter.add(Shape::mesh(mesh));
        if fx.glow {
            let orb = preview.center();
            for spread in [24.0_f32, 16.0, 10.0] {
                painter.circle_filled(
                    orb,
                    spread,
                    c32a(palette.accent, if spread > 20.0 { 0.07 } else { 0.13 }),
                );
            }
        }
        if fx.neon {
            for k in 0..4 {
                let t = k as f32 / 4.0;
                let y = preview.top() + preview.height() * (0.65 + 0.08 * t);
                painter.line_segment(
                    [pos2(preview.left(), y), pos2(preview.right(), y)],
                    Stroke::new(1.0_f32, c32a(palette.accent, 0.15)),
                );
            }
        }
        if fx.pixel_frame {
            for i in 0..6u32 {
                let x = preview.left() + preview.width() * (0.08 + i as f32 * 0.16);
                painter.rect_filled(
                    egui::Rect::from_min_size(pos2(x, preview.bottom() - 14.0), vec2(5.0, 5.0)),
                    0.0,
                    c32a(palette.accent, 0.22),
                );
            }
        }
        let glass = preview.shrink2(vec2(20.0, 14.0));
        let glass_r = if fx.pixel_frame { 2.0 } else { 8.0 };
        let glass_alpha = if fx.blur { 0.55 } else { 0.78 };
        painter.rect_filled(glass, glass_r, c32a(palette.panel_bg, glass_alpha));
        let stroke = if fx.neon {
            Stroke::new(1.5_f32, c32a(palette.accent, 0.9))
        } else if fx.blur {
            Stroke::new(1.0_f32, c32a(palette.text, 0.16))
        } else {
            Stroke::new(1.0_f32, c32a(palette.border, 0.8))
        };
        painter.rect_stroke(glass, glass_r, stroke, egui::StrokeKind::Inside);
        if fx.blur {
            painter.line_segment(
                [
                    pos2(glass.left() + 8.0, glass.top() + 1.5),
                    pos2(glass.right() - 8.0, glass.top() + 1.5),
                ],
                Stroke::new(1.2_f32, c32a(palette.text, 0.25)),
            );
        }
        if fx.pixel_frame {
            paint_pixel_corners(painter, glass, &palette, 1.0, 2.0);
        }
        let orb = preview.center();
        if fx.glow {
            painter.circle_filled(orb, 15.0, c32a(palette.accent, 0.22));
        }
        painter.circle_filled(orb, 9.0, c32(palette.accent));
        painter.circle_filled(orb, 3.0, c32(palette.on_accent));
        for (i, color) in [palette.text, palette.text_muted, palette.selection]
            .into_iter()
            .enumerate()
        {
            painter.circle_filled(
                pos2(
                    preview.left() + 12.0 + i as f32 * 11.0,
                    preview.bottom() - 10.0,
                ),
                3.0,
                c32(color),
            );
        }
    }
    painter.rect_stroke(
        preview,
        9.0,
        Stroke::new(1.0_f32, c32a(palette.text, 0.14)),
        egui::StrokeKind::Inside,
    );
    if builtin.has_artwork() {
        let badge =
            egui::Rect::from_min_size(preview.left_top() + vec2(8.0, 8.0), vec2(42.0, 18.0));
        painter.rect_filled(badge, 9.0, c32a(palette.window_bg, 0.78));
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "фото",
            FontId::proportional(10.0),
            c32(palette.text),
        );
    }
    if active {
        let check = preview.right_top() + vec2(-15.0, 15.0);
        painter.circle_filled(check, 8.0, c32(palette.accent));
        painter.circle_filled(check, 3.0, c32(palette.on_accent));
    }

    let title_pos = pos2(rect.left() + 12.0, preview.bottom() + 22.0);
    painter.text(
        title_pos,
        Align2::LEFT_CENTER,
        builtin.label(),
        FontId::proportional(14.0),
        c32(palette.text),
    );
    let subtitle = if active {
        "выбрана"
    } else if builtin.has_artwork() {
        "фото-тема · нажмите"
    } else {
        "нажмите"
    };
    painter.text(
        pos2(rect.left() + 12.0, preview.bottom() + 43.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(10.5),
        if active {
            c32(palette.accent)
        } else {
            c32(palette.text_muted)
        },
    );
    response
}

fn background_editor(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Фон окна").strong().color(c32(theme.text)));
        ui.add_space(6.0);

        let mut kind = BgKind::of(&app.background);
        let mut open_picker = false;
        egui::ComboBox::from_id_salt("bg-kind")
            .selected_text(kind.label())
            .width(300.0)
            .show_ui(ui, |ui| {
                for option in BgKind::ALL {
                    if ui
                        .selectable_value(&mut kind, option, option.label())
                        .changed()
                    {
                        app.background = option.default_for(theme);
                        if option == BgKind::Image {
                            open_picker = true;
                        }
                    }
                }
            });
        ui.add_space(8.0);

        match &mut app.background {
            Background::ThemeDefault => {
                ui.label(
                    RichText::new(
                        "Космический градиент из цветов выбранной темы: мягкое свечение акцента и звёзды.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
            }
            Background::Solid { color } => {
                rgba_editor(ui, "Цвет фона", color);
            }
            Background::Gradient {
                from,
                to,
                angle_deg,
            } => {
                rgba_editor(ui, "Цвет 1", from);
                rgba_editor(ui, "Цвет 2", to);
                ui.add(
                    egui::Slider::new(angle_deg, 0.0..=360.0)
                        .text("Угол (° от направления вправо по часовой)")
                        .fixed_decimals(0),
                );
            }
            Background::Blur {
                color,
                accent,
                radius,
            } => {
                rgba_editor(ui, "Основной цвет", color);
                rgba_editor(ui, "Цвет свечения", accent);
                ui.add(
                    egui::Slider::new(radius, 40.0..=400.0)
                        .text("Радиус пятен")
                        .fixed_decimals(0),
                );
                ui.label(
                    RichText::new("Процедурное свечение: мягкие пятна акцентного цвета.")
                        .small()
                        .color(c32(theme.text_muted)),
                );
            }
            Background::Image { path, dim, blur } => {
                ui.horizontal(|ui| {
                    ui.label("Файл:");
                    let mut text = path.display().to_string();
                    let width = (ui.available_width() - 128.0).max(120.0);
                    let resp = ui.add(
                        TextEdit::singleline(&mut text)
                            .desired_width(width)
                            .hint_text("/путь/к/фоновой_картинке.jpg, .png или .gif"),
                    );
                    if resp.changed() {
                        *path = std::path::PathBuf::from(text.trim());
                    }
                    if ui.button("Выбрать файл…").clicked() {
                        open_picker = true;
                    }
                });
                ui.add(egui::Slider::new(dim, 0.0..=1.0).text("Затемнение"));
                ui.add(egui::Slider::new(blur, 0.0..=1.0).text("Размытие"));
                ui.label(
                    RichText::new(
                        "PNG, JPEG и GIF (анимированный GIF крутится сам). Картинка масштабируется по принципу cover и декодируется в фоновом потоке. Можно просто перетащить файл в окно.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
                if app
                    .bg_renderer
                    .error
                    .as_ref()
                    .is_some_and(|e| !e.is_empty())
                {
                    let error = app.bg_renderer.error.clone().unwrap_or_default();
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            }
        }
        if open_picker {
            app.pick_background();
        }
    });

    ui.add_space(12.0);
    weather_editor(app, ui, theme);
}

/// Weather card: rain / snow toggle with intensity and a small live preview.
fn weather_editor(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Погода на фоне")
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if app.weather.is_active() {
                    ui.label(
                        RichText::new("процедурная анимация")
                            .small()
                            .color(c32(theme.accent)),
                    );
                }
            });
        });
        ui.label(
            RichText::new(
                "Дождь или снег рисуются поверх фоновой картинки кодом, без видео и лишних файлов. Работает с любой темой и фоном.",
            )
            .small()
            .color(c32(theme.text_muted)),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for option in Weather::ALL {
                if weather_card(ui, option, app.weather == option, theme).clicked() {
                    app.weather = option;
                }
            }
        });
        if app.weather.is_active() {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Интенсивность")
                        .small()
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.spacing_mut().slider_width = (ui.available_width() - 130.0).max(120.0);
                ui.add(
                    egui::Slider::new(&mut app.weather_intensity, 0.1..=1.0)
                        .show_value(false),
                );
                ui.label(
                    RichText::new(format!(
                        "{}%",
                        (app.weather_intensity * 100.0).round() as u32
                    ))
                    .small()
                    .color(c32(theme.accent)),
                );
            });
        }
    });
}

fn weather_card(ui: &mut Ui, option: Weather, active: bool, theme: &Theme) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(132.0, 74.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let radius = fx_radius(theme, 14.0);
    let idle_alpha = if theme.overlay.blur { 0.32 } else { 0.5 };
    let bg = if active {
        c32a(theme.accent, 0.18)
    } else if hovered {
        c32a(theme.widget_hover, 0.72)
    } else {
        c32a(theme.widget_bg, idle_alpha)
    };
    painter.rect_filled(rect, radius, bg);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            if active {
                if theme.overlay.neon {
                    1.9_f32
                } else {
                    1.6_f32
                }
            } else {
                1.0_f32
            },
            if active {
                c32(theme.accent)
            } else if theme.overlay.neon {
                c32a(theme.accent, 0.45)
            } else {
                c32a(theme.border, 0.8)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let icon_center = pos2(rect.center().x, rect.top() + 25.0);
    let fg = if active {
        c32(theme.accent)
    } else {
        c32(theme.text_muted)
    };
    match option {
        Weather::Off => {
            // A simple sun disc.
            painter.circle_stroke(icon_center, 8.0, Stroke::new(1.8_f32, fg));
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = a.sin_cos();
                painter.line_segment(
                    [
                        icon_center + vec2(cos, sin) * 11.0,
                        icon_center + vec2(cos, sin) * 14.5,
                    ],
                    Stroke::new(1.6_f32, fg),
                );
            }
        }
        Weather::Rain => {
            // Cloud outline + three slanted drops.
            painter.circle_filled(icon_center + vec2(-6.0, -2.0), 6.5, fg);
            painter.circle_filled(icon_center + vec2(2.0, -5.0), 8.0, fg);
            painter.circle_filled(icon_center + vec2(8.0, -1.0), 5.5, fg);
            painter.rect_filled(
                egui::Rect::from_center_size(icon_center + vec2(1.0, 1.5), vec2(22.0, 7.0)),
                3.0,
                fg,
            );
            for dx in [-7.0, 0.0, 7.0] {
                let top = icon_center + vec2(dx + 2.0, 6.0);
                painter.line_segment([top, top + vec2(-3.0, 7.0)], Stroke::new(1.8_f32, fg));
            }
        }
        Weather::Snow => {
            for i in 0..3 {
                let a = i as f32 * std::f32::consts::PI / 3.0;
                let dir = vec2(a.cos(), a.sin());
                painter.line_segment(
                    [icon_center - dir * 11.0, icon_center + dir * 11.0],
                    Stroke::new(1.7_f32, fg),
                );
            }
            painter.circle_filled(icon_center, 2.4, fg);
        }
    }
    painter.text(
        pos2(rect.center().x, rect.bottom() - 15.0),
        Align2::CENTER_CENTER,
        option.label(),
        FontId::proportional(11.5),
        if active {
            c32(theme.text)
        } else {
            c32(theme.text_muted)
        },
    );
    let weight = if active {
        0.95
    } else if hovered {
        0.35
    } else {
        0.0
    };
    paint_fx(painter, rect, radius, theme, weight);
    response
}

fn rgba_editor(ui: &mut Ui, label: &str, color: &mut Rgba) {
    ui.horizontal(|ui| {
        let mut egui_color = c32(*color);
        if ui.color_edit_button_srgba(&mut egui_color).changed() {
            *color = Rgba::new(
                egui_color.r(),
                egui_color.g(),
                egui_color.b(),
                egui_color.a(),
            );
        }
        ui.label(label);
        ui.label(
            RichText::new(color.to_hex())
                .small()
                .monospace()
                .color(ui.visuals().weak_text_color()),
        );
    });
}

/// Simple visual theme editor: name, palette, radius/opacity and overlay
/// effects, plus an advanced TOML card below.
fn custom_theme_editor(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    editor_palette_card(app, ui, theme);
    ui.add_space(10.0);
    editor_effects_card(app, ui, theme);
    ui.add_space(10.0);
    toml_card(app, ui, theme);
}

fn editor_palette_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    let mut changed = false;
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            ui.painter()
                .circle_filled(badge.center(), 14.0, c32a(theme.accent, 0.16));
            paint_icon(ui.painter(), badge.shrink(7.0), Icon::Palette, c32(theme.accent));
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Простой редактор темы")
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.label(
                    RichText::new(
                        "Меняйте цвета и параметры — окно обновляется сразу. Чтобы взять готовую основу, выберите тему во вкладке «Все темы» и вернитесь сюда.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
            });
        });
        ui.add_space(10.0);

        // Name.
        ui.label(
            RichText::new("Название темы")
                .small()
                .color(c32(theme.text_muted)),
        );
        let name_resp = ui.add(
            TextEdit::singleline(&mut app.theme.name)
                .desired_width(280.0)
                .hint_text("Моя тема"),
        );
        if name_resp.changed() {
            changed = true;
        }
        ui.add_space(10.0);

        // Palette in two columns.
        ui.label(
            RichText::new("Цвета")
                .small()
                .strong()
                .color(c32(theme.text_muted)),
        );
        ui.add_space(4.0);
        let col_w = ((ui.available_width() - 10.0) / 2.0).max(180.0);
        egui::Grid::new("theme-palette-grid")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                changed |= color_tile(ui, "Фон окна", &mut app.theme.window_bg, theme, col_w);
                changed |= color_tile(
                    ui,
                    "Фон окна (альт.)",
                    &mut app.theme.window_bg_alt,
                    theme,
                    col_w,
                );
                ui.end_row();
                changed |= color_tile(ui, "Панели", &mut app.theme.panel_bg, theme, col_w);
                changed |= color_tile(ui, "Текст", &mut app.theme.text, theme, col_w);
                ui.end_row();
                changed |= color_tile(
                    ui,
                    "Приглушённый текст",
                    &mut app.theme.text_muted,
                    theme,
                    col_w,
                );
                changed |= color_tile(ui, "Акцент", &mut app.theme.accent, theme, col_w);
                ui.end_row();
                changed |= color_tile(
                    ui,
                    "Текст на акценте",
                    &mut app.theme.on_accent,
                    theme,
                    col_w,
                );
                changed |= color_tile(ui, "Виджеты", &mut app.theme.widget_bg, theme, col_w);
                ui.end_row();
                changed |= color_tile(
                    ui,
                    "Виджеты (наведение)",
                    &mut app.theme.widget_hover,
                    theme,
                    col_w,
                );
                changed |= color_tile(ui, "Рамки", &mut app.theme.border, theme, col_w);
                ui.end_row();
                changed |= color_tile(ui, "Выделение", &mut app.theme.selection, theme, col_w);
                changed |= color_tile(
                    ui,
                    "Дорожка прогресса",
                    &mut app.theme.progress_track,
                    theme,
                    col_w,
                );
                ui.end_row();
            });
        ui.add_space(12.0);

        // Geometry and opacity.
        ui.label(
            RichText::new("Форма")
                .small()
                .strong()
                .color(c32(theme.text_muted)),
        );
        ui.add_space(4.0);
        changed |= slider_row(
            ui,
            "Скругление углов",
            "0 — острые карточки, 24 — максимально мягкие",
            &mut app.theme.radius,
            0.0..=24.0,
            |v| format!("{:.0} px", v.round()),
            theme,
        );
        changed |= slider_row(
            ui,
            "Прозрачность панелей",
            "Насколько плотно панели перекрывают фон",
            &mut app.theme.opacity,
            0.3..=1.0,
            |v| format!("{}%", (v * 100.0).round() as u32),
            theme,
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if primary_button(ui, "Сохранить как свою тему", theme).clicked() {
                changed = true;
                app.apply_custom_theme(app.theme.clone());
                app.save_settings_now();
                app.notify("Своя тема сохранена");
            }
            if ghost_button(ui, "Сбросить к «Тёмной»", theme).clicked() {
                app.select_builtin_theme(BuiltinTheme::Dark);
                app.theme_id = "custom".to_string();
                app.theme_toml = app.theme.to_toml().unwrap_or_default();
                changed = false;
                app.notify("Редактор сброшен к тёмной теме");
            }
        });
    });
    if changed {
        app.apply_custom_theme(app.theme.clone());
    }
}

fn color_tile(ui: &mut Ui, label: &str, color: &mut Rgba, theme: &Theme, width: f32) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(c32a(theme.widget_bg, 0.55))
        .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.65)))
        .corner_radius(11.0)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width((width - 22.0).max(120.0));
            ui.horizontal(|ui| {
                let mut egui_color = c32(*color);
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size = vec2(32.0, 32.0);
                    if ui.color_edit_button_srgba(&mut egui_color).changed() {
                        *color = Rgba::new(egui_color.r(), egui_color.g(), egui_color.b(), color.a);
                        changed = true;
                    }
                });
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.add_space(1.0);
                    ui.label(
                        RichText::new(label)
                            .strong()
                            .size(12.5)
                            .color(c32(theme.text)),
                    );
                    ui.label(
                        RichText::new(color.to_hex())
                            .small()
                            .monospace()
                            .color(c32(theme.text_muted)),
                    );
                });
            });
        });
    changed
}

fn editor_effects_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    let mut changed = false;
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Эффекты оверлея и стекла")
                .strong()
                .color(c32(theme.text)),
        );
        ui.label(
            RichText::new(
                "Действуют на карточки, кнопки, фон окна и оверлей. Для «просто тёмной» темы всё выключено.",
            )
            .small()
            .color(c32(theme.text_muted)),
        );
        ui.add_space(8.0);
        let gap = 10.0;
        let width = ((ui.available_width() - gap) / 2.0).max(180.0);
        let mut effects = app.theme.overlay;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if toggle_tile(
                    ui,
                    "Свечение",
                    "ореол вокруг карточек и кнопок",
                    &mut effects.glow,
                    theme,
                    Icon::Spark,
                    width,
                    56.0,
                )
                .clicked()
                {
                    changed = true;
                }
                if toggle_tile(
                    ui,
                    "Неон",
                    "двойная обводка и сетка на фоне",
                    &mut effects.neon,
                    theme,
                    Icon::Sliders,
                    width,
                    56.0,
                )
                .clicked()
                {
                    changed = true;
                }
            });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                if toggle_tile(
                    ui,
                    "Матовое стекло",
                    "полупрозрачные панели, блик и дымка",
                    &mut effects.blur,
                    theme,
                    Icon::Overlay,
                    width,
                    56.0,
                )
                .clicked()
                {
                    changed = true;
                }
                if toggle_tile(
                    ui,
                    "Пиксельная рамка",
                    "ступенчатые уголки и мозаика",
                    &mut effects.pixel_frame,
                    theme,
                    Icon::Expand,
                    width,
                    56.0,
                )
                .clicked()
                {
                    changed = true;
                }
            });
        });
        app.theme.overlay = effects;
    });
    if changed {
        app.apply_custom_theme(app.theme.clone());
    }
}

fn toml_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Дополнительно: тема в TOML")
                .strong()
                .color(c32(theme.text)),
        );
        ui.label(
            RichText::new("Экспортируйте текущую тему, отредактируйте текст и примените обратно.")
                .small()
                .color(c32(theme.text_muted)),
        );
        ui.add_space(6.0);
        ui.add(
            TextEdit::multiline(&mut app.theme_toml)
                .code_editor()
                .desired_rows(7)
                .desired_width(f32::INFINITY)
                .hint_text("name = \"Моя тема\"\nwindow_bg = \"#0A0716\"\n..."),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Экспорт текущей темы", theme).clicked() {
                match app.theme.to_toml() {
                    Ok(text) => {
                        app.theme_toml = text;
                        app.notify("Тема экспортирована в TOML");
                    }
                    Err(error) => {
                        app.notify_error(format!("Не удалось экспортировать тему: {error}"));
                    }
                }
            }
            if primary_button(ui, "Применить TOML", theme).clicked() {
                match Theme::from_toml(&app.theme_toml) {
                    Ok(parsed) => {
                        app.apply_custom_theme(parsed);
                        app.notify("Пользовательская тема применена");
                    }
                    Err(error) => app.notify_error(format!("Ошибка темы: {error}")),
                }
            }
        });
    });
}
