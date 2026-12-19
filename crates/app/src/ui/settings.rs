//! "Настройки" tab: XDG config, audio device, overlay, library.
//!
//! Laid out as a dashboard of themed tiles and custom painted controls.

use egui::{
    pos2, vec2, Align2, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use mp_theme::Theme;

use crate::app::{MusicPlayerApp, Tab};
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button, paint_icon, primary_button, slider_row, toggle_tile, Icon};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            header(ui, &theme);
            ui.add_space(12.0);
            summary_row(app, ui, &theme);
            ui.add_space(12.0);

            config_card(app, ui, &theme);
            ui.add_space(10.0);
            audio_card(app, ui, &theme);
            ui.add_space(10.0);
            playback_card(app, ui, &theme);
            ui.add_space(10.0);
            overlay_card(app, ui, &theme);

            ui.add_space(10.0);
            ui.label(
                RichText::new(format!(
                    "Активно: тема «{}», фон «{}», эффекты: {}, погода: {}.",
                    app.theme.name,
                    app.background.kind_label(),
                    if app.fx_draft.is_active() {
                        "включены"
                    } else {
                        "выключены"
                    },
                    app.weather.label().to_lowercase()
                ))
                .small()
                .color(c32a(theme.text_muted, 0.9)),
            );
        });
}

fn header(ui: &mut Ui, theme: &Theme) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let (badge, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
        ui.painter()
            .rect_filled(badge, 14.0, c32a(theme.accent, 0.16));
        ui.painter().rect_stroke(
            badge,
            14.0,
            Stroke::new(1.0_f32, c32a(theme.accent, 0.45)),
            StrokeKind::Inside,
        );
        paint_icon(ui.painter(), badge.shrink(11.0), Icon::Gear, c32(theme.accent));
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Настройки")
                    .font(crate::ui::display_font(23.0))
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Настройки хранятся в XDG-каталоге и сохраняются автоматически (а также при выходе).",
                )
                .small()
                .color(c32(theme.text_muted)),
            );
        });
    });
}

fn summary_row(app: &MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    let gap = 10.0;
    let width = ((ui.available_width() - gap * 3.0) / 4.0).max(120.0);
    let fx_count = [
        app.fx_draft.bass_boost,
        app.fx_draft.reverb,
        app.fx_draft.echo,
        app.fx_draft.eight_d,
    ]
    .into_iter()
    .filter(|x| *x)
    .count();
    let tiles: [(&str, String, Icon); 4] = [
        ("Тема", app.theme.name.clone(), Icon::Palette),
        ("Погода", app.weather.label().to_string(), Icon::Spark),
        (
            "Эффекты",
            if fx_count == 0 {
                "выключены".to_string()
            } else {
                format!("{fx_count} активно")
            },
            Icon::Sliders,
        ),
        (
            "Оверлей",
            if app.overlay_config.visible {
                "сверху по центру".to_string()
            } else {
                "скрыт".to_string()
            },
            Icon::Overlay,
        ),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (label, value, icon) in tiles {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 68.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 14.0, c32a(theme.panel_bg, 0.66));
            painter.rect_stroke(
                rect,
                14.0,
                Stroke::new(1.0_f32, c32a(theme.border, 0.6)),
                StrokeKind::Inside,
            );
            let badge = egui::Rect::from_center_size(
                pos2(rect.left() + 28.0, rect.center().y),
                vec2(34.0, 34.0),
            );
            painter.rect_filled(badge, 10.0, c32a(theme.accent, 0.14));
            paint_icon(painter, badge.shrink(8.0), icon, c32(theme.accent));
            let tx = badge.right() + 10.0;
            painter.text(
                pos2(tx, rect.center().y - 9.0),
                Align2::LEFT_CENTER,
                label.to_uppercase(),
                FontId::proportional(8.5),
                c32(theme.text_muted),
            );
            let max_chars = (((rect.right() - tx - 10.0) / 6.2).floor() as usize).max(6);
            let value = truncate(&value, max_chars);
            painter.text(
                pos2(tx, rect.center().y + 8.0),
                Align2::LEFT_CENTER,
                value,
                FontId::proportional(12.5),
                c32(theme.text),
            );
        }
    });
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars {
        let mut s: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    } else {
        text.to_string()
    }
}

fn card_title(ui: &mut Ui, theme: &Theme, icon: Icon, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        let (badge, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
        ui.painter()
            .circle_filled(badge.center(), 14.0, c32a(theme.accent, 0.16));
        paint_icon(ui.painter(), badge.shrink(7.0), icon, c32(theme.accent));
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).strong().color(c32(theme.text)));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).small().color(c32(theme.text_muted)));
            }
        });
    });
}

fn config_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Gear,
            "Файл настроек",
            "Автосохранение в XDG config с задержкой после изменений.",
        );
        ui.add_space(8.0);
        let path = crate::settings::config_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "не удалось определить XDG config".to_string());
        Frame::new()
            .fill(c32a(theme.window_bg, 0.45))
            .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.55)))
            .corner_radius(10.0)
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    egui::Label::new(
                        RichText::new(path)
                            .small()
                            .monospace()
                            .color(c32(theme.text_muted)),
                    )
                    .truncate(),
                );
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if primary_button(ui, "Сохранить сейчас", theme).clicked() {
                app.save_settings_now();
            }
            if ghost_button(ui, "Сбросить настройки", theme).clicked() {
                app.reset_settings();
            }
            if ghost_button(ui, "Темы и фон", theme).clicked() {
                app.set_tab(Tab::Themes);
            }
        });
    });
}

fn audio_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Volume,
            "Аудиовыход",
            "Устройство вывода и общая громкость плеера.",
        );
        ui.add_space(8.0);
        let current = app.player.device_name().map(str::to_string);
        let devices = app.devices.clone();
        let mut selected = current.clone();
        let mut changed = false;
        let label = selected
            .clone()
            .unwrap_or_else(|| "Системный по умолчанию".to_string());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Устройство")
                    .small()
                    .color(c32(theme.text_muted)),
            );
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
        ui.add_space(8.0);
        let mut volume = app.player.volume();
        let mut muted = app.player.is_muted();
        if slider_row(
            ui,
            "Громкость",
            "Плавная регулировка от 0 до 100%",
            &mut volume,
            0.0..=1.0,
            |v| format!("{}%", (v * 100.0).round() as u32),
            theme,
        ) {
            app.player.set_volume(volume);
        }
        ui.add_space(8.0);
        let gap = 10.0;
        let width = ((ui.available_width() - gap) / 2.0).max(180.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if toggle_tile(
                ui,
                "Без звука",
                "временное отключение вывода",
                &mut muted,
                theme,
                Icon::Mute,
                width,
                58.0,
            )
            .clicked()
            {
                app.player.set_muted(muted);
            }
            // Output status chip filling the second column.
            let (rect, _) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
            let ok = app.player.error().is_none();
            ui.painter()
                .rect_filled(rect, 14.0, c32a(theme.widget_bg, 0.4));
            ui.painter().rect_stroke(
                rect,
                14.0,
                Stroke::new(1.0_f32, c32a(theme.border, 0.65)),
                StrokeKind::Inside,
            );
            let dot = pos2(rect.left() + 20.0, rect.center().y);
            let color = if ok { theme.accent } else { theme.text_muted };
            ui.painter().circle_filled(dot, 8.0, c32a(color, 0.18));
            ui.painter().circle_filled(dot, 3.6, c32(color));
            ui.painter().text(
                pos2(dot.x + 14.0, rect.center().y - 8.0),
                Align2::LEFT_CENTER,
                if ok {
                    "Вывод готов"
                } else {
                    "Вывод недоступен"
                },
                FontId::proportional(12.5),
                c32(theme.text),
            );
            ui.painter().text(
                pos2(dot.x + 14.0, rect.center().y + 9.0),
                Align2::LEFT_CENTER,
                app.player.device_name().unwrap_or("системное устройство"),
                FontId::proportional(10.5),
                c32(theme.text_muted),
            );
        });
    });
}

fn playback_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Music,
            "Воспроизведение и обложки",
            "Повтор трека и автоматический поиск обложек.",
        );
        ui.add_space(8.0);
        let width = ui.available_width().max(200.0);
        toggle_tile(
            ui,
            "Повторять текущий трек",
            "по окончании запускать его снова",
            &mut app.repeat,
            theme,
            Icon::Repeat,
            width,
            58.0,
        );
        ui.add_space(8.0);
        Frame::new()
            .fill(c32a(theme.window_bg, 0.32))
            .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.5)))
            .corner_radius(12.0)
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "Обложка выбирается автоматически: сначала ручной выбор на вкладке «Плеер», затем встроенная обложка из тегов файла (ID3 APIC, FLAC PICTURE, Ogg/Vorbis, MP4), затем cover.jpg / folder.jpg / front.png рядом с треком.",
                    )
                    .small()
                    .color(c32(theme.text_muted)),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    Frame::new()
                        .fill(c32a(theme.widget_bg, 0.9))
                        .stroke(Stroke::new(1.0_f32, c32a(theme.accent, 0.45)))
                        .corner_radius(8.0)
                        .inner_margin(Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Ручных обложек: {}", app.covers.len()))
                                    .small()
                                    .strong()
                                    .color(c32(theme.accent)),
                            );
                        });
                    if ghost_button(ui, "Забыть все обложки", theme).clicked() {
                        app.forget_all_covers();
                    }
                });
            });
    });
}

fn overlay_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Overlay,
            "Оверлей",
            "Компактная стеклянная плашка поверх всех окон без рамки. Её можно перетаскивать мышью, взяв за карточку; при «Сквозных кликах» перетаскивание и кнопки отключаются.",
        );
        ui.add_space(8.0);
        let gap = 10.0;
        let width = ((ui.available_width() - gap) / 2.0).max(160.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            toggle_tile(
                ui,
                "Показывать",
                "поверх всех окон",
                &mut app.overlay_config.visible,
                theme,
                Icon::Overlay,
                width,
                62.0,
            );
            toggle_tile(
                ui,
                "Сквозные клики",
                "мышь проходит сквозь (без перетаскивания)",
                &mut app.overlay_config.click_through,
                theme,
                Icon::Expand,
                width,
                62.0,
            );
        });
        ui.add_space(10.0);
        slider_row(
            ui,
            "Непрозрачность карточки",
            "Стекло остаётся читаемым даже на ярком фоне",
            &mut app.overlay_config.opacity,
            0.3..=1.0,
            |v| format!("{}%", (v * 100.0).round() as u32),
            theme,
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let (pin, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            paint_icon(
                ui.painter(),
                pin,
                Icon::Overlay,
                c32(theme.accent),
            );
            ui.label(
                RichText::new("Перетаскивается мышью за карточку · старт сверху по центру")
                    .small()
                    .color(c32(theme.text_muted)),
            );
        });
        ui.add_space(8.0);
        overlay_preview(ui, theme, &app.overlay_config);
    });
}

/// Miniature stylized preview of the compact overlay pill on a dark strip.
fn overlay_preview(ui: &mut Ui, theme: &Theme, config: &mp_overlay::OverlayConfig) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 14.0, c32a(theme.window_bg, 0.55));
    painter.rect_stroke(
        rect,
        14.0,
        Stroke::new(1.0_f32, c32a(theme.border, 0.55)),
        StrokeKind::Inside,
    );
    painter.circle_filled(
        pos2(rect.left() + 44.0, rect.bottom() + 12.0),
        46.0,
        c32a(theme.accent, 0.10),
    );
    painter.text(
        pos2(rect.left() + 14.0, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        "ПРЕДПРОСМОТР ОВЕРЛЕЯ · ПЕРЕТАСКИВАЕТСЯ МЫШЬЮ",
        FontId::proportional(8.5),
        c32(theme.text_muted),
    );
    let alpha = config.opacity;
    if !config.visible {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Оверлей скрыт",
            FontId::proportional(12.0),
            c32(theme.text_muted),
        );
        return;
    }
    let card_w = (rect.width() - 48.0).clamp(260.0, 400.0);
    let card = egui::Rect::from_center_size(
        pos2(rect.center().x, rect.center().y + 12.0),
        vec2(card_w, 52.0),
    );
    for i in (1..=3).rev() {
        painter.rect_filled(
            card.expand(i as f32 * 2.0),
            17.0 + i as f32,
            c32a(theme.accent, 0.05 * alpha),
        );
    }
    painter.rect_filled(card, 17.0, c32a(theme.panel_bg, alpha * 0.92));
    painter.rect_stroke(
        card,
        17.0,
        Stroke::new(1.0_f32, c32a(theme.accent, alpha * 0.65)),
        StrokeKind::Inside,
    );
    let cover = egui::Rect::from_min_size(card.min + vec2(10.0, 10.0), vec2(32.0, 32.0));
    painter.rect_filled(cover, 8.0, c32a(theme.widget_bg, alpha));
    paint_icon(
        painter,
        cover.shrink(8.0),
        Icon::Music,
        c32a(theme.accent, alpha),
    );
    let tx = cover.right() + 9.0;
    painter.rect_filled(
        egui::Rect::from_min_size(pos2(tx, card.top() + 13.0), vec2(78.0, 5.0)),
        2.5,
        c32a(theme.text, alpha * 0.9),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(pos2(tx, card.top() + 24.0), vec2(52.0, 4.0)),
        2.0,
        c32a(theme.text_muted, alpha * 0.8),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(pos2(tx, card.bottom() - 12.0), vec2(104.0, 3.0)),
        1.5,
        c32a(theme.progress_track, alpha),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(pos2(tx, card.bottom() - 12.0), vec2(46.0, 3.0)),
        1.5,
        c32a(theme.accent, alpha),
    );
    let cy = card.center().y;
    for (dx, r, filled) in [(-56.0, 8.0, false), (-26.0, 11.0, true), (4.0, 8.0, false)] {
        let c = pos2(card.right() + dx, cy);
        if filled {
            painter.circle_filled(c, r, c32a(theme.accent, alpha));
        } else {
            painter.circle_stroke(c, r, Stroke::new(1.0_f32, c32a(theme.border, alpha)));
        }
        paint_icon(
            painter,
            egui::Rect::from_center_size(c, vec2(r * 1.4, r * 1.4)),
            if dx == -56.0 {
                Icon::Prev
            } else if dx == -26.0 {
                Icon::Play
            } else {
                Icon::Next
            },
            if filled {
                c32a(theme.on_accent, alpha)
            } else {
                c32a(theme.text, alpha)
            },
        );
    }
    let close = pos2(card.right() - 16.0, card.top() + 16.0);
    paint_icon(
        painter,
        egui::Rect::from_center_size(close, vec2(9.0, 9.0)),
        Icon::Close,
        c32a(theme.text_muted, alpha),
    );
}
