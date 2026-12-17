//! "Настройки" tab: XDG config, audio device, overlay, library.

use egui::{RichText, ScrollArea, Ui};

use crate::app::{MusicPlayerApp, Tab};
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button, primary_button};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.label(
                RichText::new("Настройки")
                    .size(24.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Настройки хранятся в XDG-каталоге и сохраняются автоматически (а также при выходе).",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(12.0);

            // --- Config file ---
            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Файл настроек")
                        .strong()
                        .color(c32(theme.text)),
                );
                let path = crate::settings::config_path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "не удалось определить XDG config".to_string());
                ui.add(
                    egui::Label::new(
                        RichText::new(path)
                            .small()
                            .monospace()
                            .color(c32(theme.text_muted)),
                    )
                    .truncate(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, "Сохранить сейчас", &theme).clicked() {
                        app.save_settings_now();
                    }
                    if ghost_button(ui, "Сбросить настройки", &theme).clicked() {
                        app.reset_settings();
                    }
                    if ghost_button(ui, "Темы и фон", &theme).clicked() {
                        app.tab = Tab::Themes;
                    }
                });
            });
            ui.add_space(10.0);

            // --- Audio output ---
            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Аудиовыход")
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.add_space(4.0);
                let current = app.player.device_name().map(str::to_string);
                let devices = app.devices.clone();
                let mut selected = current.clone();
                let mut changed = false;
                let label = selected
                    .clone()
                    .unwrap_or_else(|| "Системный по умолчанию".to_string());
                egui::ComboBox::from_id_salt("settings-device")
                    .selected_text(label)
                    .width(300.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut selected, None, "Системный по умолчанию")
                            .changed()
                        {
                            changed = true;
                        }
                        for name in &devices {
                            if ui
                                .selectable_value(&mut selected, Some(name.clone()), name)
                                .changed()
                            {
                                changed = true;
                            }
                        }
                        if let Some(cur) = &current {
                            if !devices.contains(cur)
                                && ui
                                    .selectable_value(
                                        &mut selected,
                                        Some(cur.clone()),
                                        format!("{cur} (текущее)"),
                                    )
                                    .changed()
                            {
                                changed = true;
                            }
                        }
                    });
                if changed {
                    app.change_device(selected);
                }
                if let Some(error) = app.player.error() {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("Аудиовыход недоступен: {error}"),
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Громкость")
                        .strong()
                        .color(c32(theme.text)),
                );
                let mut volume = app.player.volume();
                let mut muted = app.player.is_muted();
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 220.0;
                    if ui
                        .add(egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false))
                        .changed()
                    {
                        app.player.set_volume(volume);
                    }
                    ui.label(
                        RichText::new(format!("{}%", (volume * 100.0).round() as u32))
                            .small()
                            .color(c32(theme.text_muted)),
                    );
                    if ui.checkbox(&mut muted, "Без звука").changed() {
                        app.player.set_muted(muted);
                    }
                });
            });
            ui.add_space(10.0);

            // --- Playback & covers ---
            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Воспроизведение и обложки")
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.add_space(4.0);
                ui.checkbox(&mut app.repeat, "Повторять текущий трек по окончании");
                ui.label(
                    RichText::new(
                        "Обложка трека выбирается вручную на вкладке «Плеер» (кнопка «Обложка…») или перетаскиванием картинки на окно. Если обложка не задана, ищутся cover.jpg / folder.jpg / front.png рядом с треком.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Сохранено обложек: {}", app.covers.len()))
                            .small()
                            .color(c32(theme.text_muted)),
                    );
                    if ghost_button(ui, "Забыть все обложки", &theme).clicked() {
                        app.covers.clear();
                        app.thumbs.clear();
                        app.cover_art = crate::cover::CoverArt::default();
                        app.notify("Обложки треков сброшены");
                    }
                });
            });
            ui.add_space(10.0);

            // --- Overlay ---
            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Оверлей").strong().color(c32(theme.text)));
                ui.label(
                    RichText::new(
                        "Отдельное прозрачное окно поверх всех окон без рамки; перерисовывается раз в секунду, фокус не забирает.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
                ui.add_space(4.0);
                ui.checkbox(
                    &mut app.overlay_config.visible,
                    "Показывать оверлей поверх всех окон",
                );
                ui.checkbox(
                    &mut app.overlay_config.click_through,
                    "Сквозные клики (мышь проходит сквозь оверлей)",
                );
                ui.add(
                    egui::Slider::new(&mut app.overlay_config.opacity, 0.3..=1.0)
                        .text("Непрозрачность карточки"),
                );
                ui.horizontal(|ui| {
                    if let Some([x, y]) = app.overlay_config.position {
                        ui.label(
                            RichText::new(format!("Позиция окна: {x:.0}, {y:.0}"))
                                .small()
                                .color(c32(theme.text_muted)),
                        );
                        if ui.small_button("Сбросить позицию").clicked() {
                            app.overlay_config.position = None;
                        }
                    } else {
                        ui.label(
                            RichText::new(
                                "Позиция окна: по умолчанию (перетаскивается за заголовок)",
                            )
                            .small()
                            .color(c32(theme.text_muted)),
                        );
                    }
                });
            });

            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Активно: тема «{}», фон «{}», эффекты: {}.",
                    app.theme.name,
                    app.background.kind_label(),
                    if app.fx_draft.is_active() {
                        "включены"
                    } else {
                        "выключены"
                    }
                ))
                .small()
                .color(c32a(theme.text_muted, 0.9)),
            );
        });
}
