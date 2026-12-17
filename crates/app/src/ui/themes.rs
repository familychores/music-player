//! "Темы" tab: minimalist built-in themes, background editor (incl. GIF/JPEG/PNG) and TOML theme editor.

use egui::{pos2, vec2, Mesh, RichText, ScrollArea, Sense, Shape, Stroke, TextEdit, Ui};
use mp_theme::{Background, BuiltinTheme, Rgba, Theme};

use crate::app::MusicPlayerApp;
use crate::background::BgKind;
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button, primary_button};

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
                    "Минималистичные встроенные темы рисуются кодом. Фоном может быть тема, градиент, свечение или ваша картинка PNG / JPEG / GIF (анимированный GIF тоже работает).",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(12.0);

            builtin_grid(app, ui, &theme);
            ui.add_space(12.0);
            background_editor(app, ui, &theme);
            ui.add_space(12.0);
            toml_editor(app, ui, &theme);
        });
}

fn builtin_grid(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    let mut chosen: Option<BuiltinTheme> = None;
    ui.horizontal_wrapped(|ui| {
        for builtin in BuiltinTheme::ALL {
            let palette = builtin.theme();
            let active = app.theme_id == builtin.id();
            let border_color = if active {
                c32(theme.accent)
            } else {
                c32a(theme.border, 0.8)
            };
            let inner = egui::Frame::new()
                .fill(c32a(palette.window_bg, 0.92))
                .stroke(Stroke::new(
                    if active { 2.0_f32 } else { 1.0_f32 },
                    border_color,
                ))
                .corner_radius(16.0)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_width(158.0);
                    let (preview, _) = ui.allocate_exact_size(vec2(158.0, 70.0), Sense::hover());
                    let painter = ui.painter();
                    // Mini preview of the theme: gradient background, glowing accent orb and glass card.
                    let mut mesh = Mesh::default();
                    mesh.colored_vertex(preview.left_top(), c32(palette.window_bg));
                    mesh.colored_vertex(preview.right_top(), c32(palette.window_bg_alt));
                    mesh.colored_vertex(preview.left_bottom(), c32(palette.window_bg));
                    mesh.colored_vertex(preview.right_bottom(), c32(palette.window_bg_alt));
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(1, 3, 2);
                    painter.add(Shape::mesh(mesh));
                    painter.rect_filled(
                        preview.shrink2(vec2(20.0, 14.0)),
                        8.0,
                        c32a(palette.panel_bg, 0.78),
                    );
                    painter.rect_stroke(
                        preview.shrink2(vec2(20.0, 14.0)),
                        8.0,
                        Stroke::new(1.0_f32, c32a(palette.border, 0.8)),
                        egui::StrokeKind::Inside,
                    );
                    let orb = preview.center();
                    painter.circle_filled(orb, 15.0, c32a(palette.accent, 0.22));
                    painter.circle_filled(orb, 9.0, c32(palette.accent));
                    painter.circle_filled(orb, 3.0, c32(palette.on_accent));
                    // Swatch dots.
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
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(builtin.label())
                            .strong()
                            .color(c32(palette.text)),
                    );
                    ui.label(
                        RichText::new(if active {
                            "выбрана"
                        } else {
                            "нажмите"
                        })
                        .small()
                        .color(c32(palette.text_muted)),
                    );
                });
            let response = ui.interact(
                inner.response.rect,
                ui.id().with(("theme-card", builtin.id())),
                Sense::click(),
            );
            if response.hovered() {
                ui.painter().rect_stroke(
                    inner.response.rect.expand(1.0),
                    17.0,
                    Stroke::new(1.5_f32, c32a(palette.accent, 0.8)),
                    egui::StrokeKind::Outside,
                );
            }
            if response.clicked() {
                chosen = Some(builtin);
            }
            ui.add_space(6.0);
        }
    });
    if let Some(builtin) = chosen {
        app.theme = builtin.theme();
        app.theme_id = builtin.id().to_string();
        app.theme_toml = app.theme.to_toml().unwrap_or_default();
        app.notify(format!("Тема: {}", builtin.label()));
    }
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

fn toml_editor(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Своя тема (TOML)")
                .strong()
                .color(c32(theme.text)),
        );
        ui.label(
            RichText::new("Экспортируйте текущую тему, измените цвета и примените обратно.")
                .small()
                .color(c32(theme.text_muted)),
        );
        ui.add_space(6.0);
        ui.add(
            TextEdit::multiline(&mut app.theme_toml)
                .code_editor()
                .desired_rows(8)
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
                        let parsed = parsed.sanitized();
                        app.theme = parsed;
                        app.theme_id = "custom".to_string();
                        app.notify("Пользовательская тема применена");
                    }
                    Err(error) => app.notify_error(format!("Ошибка темы: {error}")),
                }
            }
        });
    });
}
