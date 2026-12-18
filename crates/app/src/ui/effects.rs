//! "Эффекты" tab: gain, bass boost, speed presets, reverb, echo, 8D.
//!
//! Styled as a chain of themed glass cards with custom painted sliders,
//! preset tiles and icon toggle tiles instead of plain form controls.

use egui::{pos2, vec2, Align2, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Ui};
use mp_audio::SpeedMode;

use crate::app::MusicPlayerApp;
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button, paint_icon, preset_tile, slider_row, toggle_tile, Icon};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            header(app, ui, &theme);
            ui.add_space(12.0);

            speed_card(app, ui, &theme);
            ui.add_space(10.0);
            gain_card(app, ui, &theme);
            ui.add_space(10.0);
            space_card(app, ui, &theme);
            ui.add_space(10.0);
            chain_card(app, ui, &theme);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, "Сбросить эффекты", &theme).clicked() {
                    app.fx_draft.reset();
                    app.notify("Эффекты сброшены");
                }
                ui.label(
                    RichText::new("Изменения применяются автоматически после отпускания ползунка.")
                        .small()
                        .color(c32(theme.text_muted)),
                );
            });
        });

    // Apply once the pointer is released so dragging the slider does not
    // restart a background render on every frame.
    let pointer_down = ui.ctx().input(|i| i.pointer.any_down());
    let draft = app.fx_draft.clone().sanitized();
    if draft != *app.player.effects() && !pointer_down {
        app.update_effects(draft);
    }
}

fn active_count(app: &MusicPlayerApp) -> usize {
    let fx = &app.fx_draft;
    let mut count = 0usize;
    if fx.bass_boost {
        count += 1;
    }
    if fx.reverb {
        count += 1;
    }
    if fx.echo {
        count += 1;
    }
    if fx.eight_d {
        count += 1;
    }
    if (fx.gain - 1.0).abs() > 0.01 {
        count += 1;
    }
    if fx.speed != SpeedMode::Normal {
        count += 1;
    }
    count
}

fn header(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &mp_theme::Theme) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        // Icon badge.
        let (badge, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
        ui.painter()
            .rect_filled(badge, 14.0, c32a(theme.accent, 0.16));
        ui.painter().rect_stroke(
            badge,
            14.0,
            Stroke::new(1.0_f32, c32a(theme.accent, 0.45)),
            egui::StrokeKind::Inside,
        );
        paint_icon(
            ui.painter(),
            badge.shrink(11.0),
            Icon::Sliders,
            c32(theme.accent),
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Эффекты")
                    .size(24.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Обработка идёт через vf_audio-fx в фоновом потоке: трек пересчитывается без заморозки окна, позиция и пауза сохраняются.",
                )
                .small()
                .color(c32(theme.text_muted)),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let active = active_count(app);
            let (label, color) = if active == 0 {
                ("выключены".to_string(), theme.text_muted)
            } else {
                (format!("активно {active} из 6"), theme.accent)
            };
            Frame::new()
                .fill(c32a(theme.widget_bg, 0.85))
                .stroke(Stroke::new(1.0_f32, c32a(color, 0.55)))
                .corner_radius(12.0)
                .inner_margin(Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let dot = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover()).0;
                        ui.painter().circle_filled(
                            dot.center(),
                            3.5,
                            if active > 0 {
                                c32(theme.accent)
                            } else {
                                c32a(theme.text_muted, 0.6)
                            },
                        );
                        ui.label(RichText::new(label).small().strong().color(c32(color)));
                    });
                });
        });
    });
}

fn card_title(ui: &mut Ui, theme: &mp_theme::Theme, icon: Icon, title: &str, subtitle: &str) {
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

fn speed_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &mp_theme::Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Sliders,
            "Скорость и высота",
            "Выберите готовый пресет — темп и тон пересчитываются в фоне.",
        );
        ui.add_space(10.0);
        let modes = [
            (SpeedMode::Normal, "Оригинал", "1.0× · без изменений"),
            (SpeedMode::Slow, "Замедление", "0.8× · тон сохраняется"),
            (SpeedMode::SpeedUp, "Ускорение", "1.25× · тон сохраняется"),
            (SpeedMode::Nightcore, "Nightcore", "1.25× · тон выше"),
        ];
        let gap = 8.0;
        let width = ((ui.available_width() - gap * 3.0) / 4.0).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (mode, title, subtitle) in modes {
                if preset_tile(
                    ui,
                    title,
                    subtitle,
                    app.fx_draft.speed == mode,
                    theme,
                    width,
                    70.0,
                )
                .clicked()
                {
                    app.fx_draft.speed = mode;
                }
            }
        });
    });
}

fn gain_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &mp_theme::Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Volume,
            "Усиление",
            "1.00 — исходная громкость, выше — громче, ниже — тише.",
        );
        ui.add_space(8.0);
        slider_row(
            ui,
            "Множитель громкости",
            "Диапазон 0.00 … 2.00",
            &mut app.fx_draft.gain,
            0.0..=2.0,
            |v| format!("×{v:.2}"),
            theme,
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (label, value) in [
                ("Тише · 0.75", 0.75_f32),
                ("Оригинал · 1.00", 1.0),
                ("Громче · 1.40", 1.4),
            ] {
                let active = (app.fx_draft.gain - value).abs() < 0.005;
                if preset_tile(ui, label, "", active, theme, 128.0, 34.0).clicked() {
                    app.fx_draft.gain = value;
                }
            }
        });
    });
}

fn space_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &mp_theme::Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Spark,
            "Тон и пространство",
            "Нажмите на карточку, чтобы включить или выключить эффект.",
        );
        ui.add_space(10.0);
        let gap = 10.0;
        let width = ((ui.available_width() - gap) / 2.0).max(180.0);
        let height = 70.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                toggle_tile(
                    ui,
                    "Bass boost",
                    "низкая полка +6 дБ ниже 120 Гц",
                    &mut app.fx_draft.bass_boost,
                    theme,
                    Icon::Bass,
                    width,
                    height,
                );
                toggle_tile(
                    ui,
                    "Эхо",
                    "задержка 300 мс, обратная связь 35%",
                    &mut app.fx_draft.echo,
                    theme,
                    Icon::Echo,
                    width,
                    height,
                );
            });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                toggle_tile(
                    ui,
                    "Реверберация",
                    "концертный зал, wet 40%",
                    &mut app.fx_draft.reverb,
                    theme,
                    Icon::Reverb,
                    width,
                    height,
                );
                toggle_tile(
                    ui,
                    "8D-звук",
                    "вращение панорамы, 8 с на оборот",
                    &mut app.fx_draft.eight_d,
                    theme,
                    Icon::Orbit,
                    width,
                    height,
                );
            });
        });
    });
}

fn chain_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &mp_theme::Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            theme,
            Icon::Music,
            "Цепочка обработки",
            "Активные звенья подсвечиваются акцентом темы.",
        );
        ui.add_space(10.0);
        let fx = &app.fx_draft;
        let steps: [(&str, bool); 7] = [
            ("Source", true),
            ("Stretch", fx.speed != SpeedMode::Normal),
            ("EQ", fx.bass_boost),
            ("Reverb", fx.reverb),
            ("Echo", fx.echo),
            ("Gain", (fx.gain - 1.0).abs() > 0.01),
            ("8D map", fx.eight_d),
        ];
        let gap = 24.0;
        let count = steps.len() as f32;
        let width = ((ui.available_width() - gap * (count - 1.0)) / count).max(72.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (label, active)) in steps.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
                let painter = ui.painter();
                let active = *active;
                let fill = if active {
                    c32a(theme.accent, 0.20)
                } else {
                    c32a(theme.widget_bg, 0.55)
                };
                painter.rect_filled(rect, 11.0, fill);
                painter.rect_stroke(
                    rect,
                    11.0,
                    Stroke::new(
                        1.0_f32,
                        if active {
                            c32a(theme.accent, 0.8)
                        } else {
                            c32a(theme.border, 0.6)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    *label,
                    FontId::proportional(11.0),
                    if active {
                        c32(theme.text)
                    } else {
                        c32(theme.text_muted)
                    },
                );
                if i + 1 < steps.len() {
                    let start = pos2(rect.right() + 5.0, rect.center().y);
                    let end = pos2(rect.right() + gap - 5.0, rect.center().y);
                    let color = c32a(theme.accent, 0.65);
                    painter.line_segment([start, end], Stroke::new(1.5_f32, color));
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            pos2(end.x + 3.0, end.y),
                            pos2(end.x - 3.0, end.y - 4.0),
                            pos2(end.x - 3.0, end.y + 4.0),
                        ],
                        color,
                        Stroke::NONE,
                    ));
                }
            }
        });
        ui.add_space(12.0);

        // Status strip with live equalizer bars.
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(strip, 13.0, c32a(theme.window_bg, 0.35));
        painter.rect_stroke(
            strip,
            13.0,
            Stroke::new(1.0_f32, c32a(theme.border, 0.5)),
            egui::StrokeKind::Inside,
        );
        let time = ui.input(|i| i.time) as f32;
        let playing = app.is_playing();
        let bars = 18usize;
        let bar_w = 4.0_f32;
        let gap = 3.0_f32;
        let bx = strip.left() + 14.0;
        let by = strip.center().y;
        let active = app.fx_draft.is_active();
        for i in 0..bars {
            let phase = i as f32 * 0.55;
            let wave = if playing || active {
                0.35 + 0.65 * ((time * (3.0 + (i % 5) as f32 * 0.7) + phase).sin() * 0.5 + 0.5)
            } else {
                0.18 + 0.10 * (i as f32 * 0.7).sin().abs()
            };
            let h = 5.0 + wave * 26.0;
            let bar = egui::Rect::from_min_size(
                pos2(bx + i as f32 * (bar_w + gap), by - h * 0.5),
                vec2(bar_w, h),
            );
            let color = if active {
                c32a(theme.accent, 0.35 + 0.55 * wave)
            } else {
                c32a(theme.text_muted, 0.35)
            };
            painter.rect_filled(bar, 2.0, color);
        }
        let (status, color) = if app.preparing {
            ("Применяется в фоновом потоке…", theme.accent)
        } else if active {
            ("Эффекты активны", theme.accent)
        } else {
            ("Эффекты выключены", theme.text_muted)
        };
        let sx = bx + bars as f32 * (bar_w + gap) + 14.0;
        painter.text(
            pos2(sx, by - 7.0),
            Align2::LEFT_CENTER,
            status,
            FontId::proportional(12.5),
            c32(color),
        );
        painter.text(
            pos2(sx, by + 9.0),
            Align2::LEFT_CENTER,
            format!(
                "Темп: {} · Усиление ×{:.2}",
                app.fx_draft.speed.label(),
                app.fx_draft.gain
            ),
            FontId::proportional(10.5),
            c32(theme.text_muted),
        );
    });
}
