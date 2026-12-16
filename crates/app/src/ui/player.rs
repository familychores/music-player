//! "Плеер" tab: now playing card, effects/lyrics summary, output info.

use egui::{Frame, Margin, RichText, Stroke, Ui};
use mp_audio::SpeedMode;
use mp_theme::Theme;

use crate::app::{MusicPlayerApp, Tab};
use crate::theme_ext::{c32, c32a};
use crate::ui::{self, card, chip};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            now_playing_card(app, ui, &theme);
            ui.add_space(12.0);
            ui.columns(2, |cols| {
                effects_summary(app, &mut cols[0], &theme);
                lyrics_summary(app, &mut cols[1], &theme);
            });
            ui.add_space(12.0);
            overlay_card(app, ui, &theme);
            ui.add_space(12.0);
            output_card(app, ui, &theme);
        });
}

fn now_playing_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui::cover_placeholder(ui, 186.0, theme);
            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.set_min_width((ui.available_width() - 4.0).max(120.0));
                ui.label(
                    RichText::new("СЕЙЧАС ИГРАЕТ")
                        .small()
                        .strong()
                        .color(c32(theme.accent)),
                );
                ui.add_space(4.0);
                let title = if app.meta.title.is_empty() {
                    "Ничего не играет".to_string()
                } else {
                    app.meta.title.clone()
                };
                ui.add(
                    egui::Label::new(RichText::new(title).size(28.0).strong().color(c32(theme.text)))
                        .truncate(),
                );
                let artist = if app.meta.artist.is_empty() {
                    "—".to_string()
                } else {
                    app.meta.artist.clone()
                };
                ui.add(
                    egui::Label::new(RichText::new(artist).size(17.0).color(c32(theme.text_muted)))
                        .truncate(),
                );
                if let Some(album) = &app.meta.album {
                    ui.label(RichText::new(format!("Альбом: {album}")).small().color(c32(theme.text_muted)));
                }
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    let state = if !app.player.has_track() {
                        "Остановлено"
                    } else if app.player.is_playing() {
                        "Играет"
                    } else {
                        "Пауза"
                    };
                    chip(ui, state, theme);
                    if let Some(info) = &app.track_info {
                        let ext = info
                            .path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("audio")
                            .to_ascii_uppercase();
                        chip(ui, &ext, theme);
                        chip(ui, &format!("{} кГц", info.sample_rate / 1000), theme);
                        chip(ui, &ui::format_time(info.duration_secs), theme);
                    }
                    if app.player.is_muted() {
                        chip(ui, "Без звука", theme);
                    }
                });

                if let Some(info) = &app.track_info {
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(info.path.display().to_string())
                                .small()
                                .color(c32(theme.text_muted)),
                        )
                        .truncate(),
                    );
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui::primary_button(ui, "Открыть файлы", theme).clicked() {
                        app.open_browser();
                    }
                    if ui::ghost_button(ui, "Остановить", theme).clicked() {
                        app.stop_playback();
                    }
                    if ui::ghost_button(ui, "Очередь", theme).clicked() {
                        app.tab = Tab::Queue;
                    }
                });
            });
        });
    });
}

fn effects_summary(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(118.0);
        ui.label(RichText::new("Эффекты").strong().color(c32(theme.text)));
        ui.add_space(6.0);
        let fx = app.player.effects();
        if fx.is_active() {
            ui.horizontal_wrapped(|ui| {
                if (fx.gain - 1.0).abs() > 0.001 {
                    chip(ui, &format!("Усиление ×{:.2}", fx.gain), theme);
                }
                if fx.bass_boost {
                    chip(ui, "Bass boost", theme);
                }
                if fx.speed != SpeedMode::Normal {
                    chip(ui, fx.speed.label(), theme);
                }
                if fx.reverb {
                    chip(ui, "Реверб", theme);
                }
                if fx.echo {
                    chip(ui, "Эхо", theme);
                }
                if fx.eight_d {
                    chip(ui, "8D", theme);
                }
            });
        } else {
            ui.label(
                RichText::new("Эффекты выключены — чистый звук.")
                    .small()
                    .color(c32(theme.text_muted)),
            );
        }
        ui.add_space(8.0);
        if ui::ghost_button(ui, "Настроить эффекты", theme).clicked() {
            app.tab = Tab::Effects;
        }
    });
}

fn lyrics_summary(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(118.0);
        ui.label(RichText::new("Текст песни").strong().color(c32(theme.text)));
        ui.add_space(6.0);
        let summary = match &app.lyrics.kind {
            Some(crate::app::LyricsKind::Synced(lyrics)) => {
                let pos = app.player.position();
                lyrics
                    .line_at(pos)
                    .and_then(|i| lyrics.lines.get(i))
                    .map(|l| l.text.clone())
                    .unwrap_or_else(|| "Текст загружен".to_string())
            }
            Some(crate::app::LyricsKind::Plain(lines)) => {
                lines.first().cloned().unwrap_or_else(|| "Текст загружен".to_string())
            }
            None => app
                .lyrics
                .status
                .clone()
                .unwrap_or_else(|| "Текст ещё не загружен".to_string()),
        };
        ui.add(
            egui::Label::new(RichText::new(summary).color(c32(theme.text_muted)))
                .truncate(),
        );
        ui.add_space(8.0);
        if ui::ghost_button(ui, "Открыть текст", theme).clicked() {
            app.tab = Tab::Lyrics;
        }
    });
}

fn output_card(app: &MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    Frame::new()
        .fill(c32a(theme.panel_bg, 0.84 * theme.opacity))
        .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.85)))
        .corner_radius(theme.radius.round().clamp(4.0, 24.0) as u8)
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Аудиовыход:").strong().color(c32(theme.text)));
                match app.player.error() {
                    Some(error) => {
                        ui.label(
                            RichText::new(error)
                                .small()
                                .color(ui.visuals().error_fg_color),
                        );
                    }
                    None => {
                        let device = app.player.device_name().unwrap_or("системный по умолчанию");
                        ui.label(RichText::new(device).small().color(c32(theme.text_muted)));
                    }
                }
                ui.label(
                    RichText::new(format!("· доступно устройств: {}", app.devices.len()))
                        .small()
                        .color(c32(theme.text_muted)),
                );
            });
        });
}

fn overlay_card(app: &mut MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Оверлей").strong().color(c32(theme.text)));
        ui.label(
            RichText::new(
                "Отдельное прозрачное окно поверх всех окон без рамки. Перерисовывается раз в секунду и не забирает фокус; перетаскивается за строку названия трека.",
            )
            .small()
            .color(c32(theme.text_muted)),
        );
        ui.add_space(6.0);
        ui.checkbox(
            &mut app.overlay_config.visible,
            "Показывать оверлей поверх всех окон",
        );
        ui.checkbox(
            &mut app.overlay_config.click_through,
            "Сквозные клики (мышь проходит сквозь оверлей)",
        );
        ui.checkbox(
            &mut app.overlay_config.show_lyrics,
            "Показывать строку текста в оверлее",
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 180.0;
            ui.add(
                egui::Slider::new(&mut app.overlay_config.opacity, 0.3..=1.0)
                    .text("Непрозрачность карточки")
                    .fixed_decimals(2),
            );
        });
        if let Some([x, y]) = app.overlay_config.position {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Позиция окна: {x:.0}, {y:.0}"))
                        .small()
                        .color(c32(theme.text_muted)),
                );
                if ui.small_button("Сбросить позицию").clicked() {
                    app.overlay_config.position = None;
                }
            });
        }
    });
}
