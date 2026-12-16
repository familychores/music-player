//! "Темы" tab: 7 built-in procedural themes, TOML theme editor, background editor.

use egui::{vec2, CornerRadius, Frame, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui};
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
                RichText::new("Темы")
                    .size(20.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Все 7 встроенных тем нарисованы кодом (без картинок). Можно применить свою тему из TOML и выбрать фон окна.",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(10.0);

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
            let inner = Frame::new()
                .fill(c32a(palette.window_bg, 0.95))
                .stroke(Stroke::new(if active { 2.0_f32 } else { 1.0_f32 }, border_color))
                .corner_radius(10.0)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_width(172.0);
                    ui.set_min_height(74.0);
                    ui.horizontal(|ui| {
                        let swatches = [
                            palette.window_bg,
                            palette.panel_bg,
                            palette.accent,
                            palette.text,
                            palette.text_muted,
                        ];
                        for (i, color) in swatches.into_iter().enumerate() {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(28.0, 16.0), Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(if i == 0 { 4 } else { 1 }),
                                c32(color),
                            );
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(builtin.label())
                            .strong()
                            .color(c32(palette.text)),
                    );
                    ui.label(
                        RichText::new(if active { "выбрана" } else { "нажмите" })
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
                    11.0,
                    Stroke::new(1.5_f32, c32a(palette.accent, 0.8)),
                    egui::StrokeKind::Outside,
                );
            }
            if response.clicked() {
                chosen = Some(builtin);
            }
            ui.add_space(4.0);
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
        egui::ComboBox::from_id_salt("bg-kind")
            .selected_text(kind.label())
            .width(260.0)
            .show_ui(ui, |ui| {
                for option in BgKind::ALL {
                    if ui
                        .selectable_value(&mut kind, option, option.label())
                        .changed()
                    {
                        app.background = option.default_for(theme);
                    }
                }
            });
        ui.add_space(8.0);

        match &mut app.background {
            Background::ThemeDefault => {
                ui.label(
                    RichText::new("Используется градиент из цветов выбранной темы.")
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
                    RichText::new("Процедурное размытие: мягкие светящиеся пятна акцентного цвета.")
                        .small()
                        .color(c32(theme.text_muted)),
                );
            }
            Background::Image { path, dim, blur } => {
                ui.horizontal(|ui| {
                    ui.label("Файл:");
                    let mut text = path.display().to_string();
                    let width = (ui.available_width() - 8.0).max(120.0);
                    let resp = ui.add(
                        TextEdit::singleline(&mut text)
                            .desired_width(width)
                            .hint_text("/путь/к/картинке.png или .jpg"),
                    );
                    if resp.changed() {
                        *path = std::path::PathBuf::from(text.trim());
                    }
                });
                ui.add(egui::Slider::new(dim, 0.0..=1.0).text("Затемнение"));
                ui.add(egui::Slider::new(blur, 0.0..=1.0).text("Размытие"));
                ui.label(
                    RichText::new("Поддерживаются PNG и JPEG. Картинка масштабируется по принципу cover.")
                        .small()
                        .color(c32(theme.text_muted)),
                );
                if let Some(error) = &app.bg_renderer.error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            }
        }
    });
}

fn rgba_editor(ui: &mut Ui, label: &str, color: &mut Rgba) {
    ui.horizontal(|ui| {
        let mut egui_color = c32(*color);
        if ui.color_edit_button_srgba(&mut egui_color).changed() {
            *color = Rgba::new(egui_color.r(), egui_color.g(), egui_color.b(), egui_color.a());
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
                .desired_rows(9)
                .desired_width(f32::INFINITY)
                .hint_text("name = \"My theme\"\nwindow_bg = \"#101420\"\n..."),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ghost_button(ui, "Экспорт текущей темы", theme).clicked() {
                match app.theme.to_toml() {
                    Ok(text) => {
                        app.theme_toml = text;
                        app.notify("Тема экспортирована в TOML");
                    }
                    Err(error) => app.notify_error(format!("Не удалось экспортировать тему: {error}")),
                }
            }
            if primary_button(ui, "Применить TOML", theme).clicked() {
                match Theme::from_toml(&app.theme_toml) {
                    Ok(parsed) => {
                        let parsed = parsed.sanitized();
                        app.theme = parsed;
                        app.theme_id = "custom".to_string();
                        app.custom_theme = Some(app.theme_toml.clone());
                        app.notify("Пользовательская тема применена");
                    }
                    Err(error) => app.notify_error(format!("Ошибка темы: {error}")),
                }
            }
        });
    });
}
