//! "Очередь" tab: playlist management.

use std::path::{Path, PathBuf};

use egui::{Align, Color32, Frame, Layout, Margin, RichText, Sense, Stroke, Ui};

use crate::app::{MusicPlayerApp, TrackMeta};
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button, primary_button};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(
            RichText::new(format!("Очередь · {}", app.queue.len()))
                .size(20.0)
                .strong()
                .color(c32(theme.text)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ghost_button(ui, "Очистить", &theme).clicked() && !app.queue.is_empty() {
                app.clear_queue();
            }
            if primary_button(ui, "Добавить файлы", &theme).clicked() {
                app.open_browser();
            }
        });
    });
    ui.add_space(10.0);

    if app.queue.is_empty() {
        card(&theme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(
                    RichText::new("Очередь пуста")
                        .size(18.0)
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.label(
                    RichText::new(
                        "Нажмите «Добавить файлы» или перетащите папку в проводнике — поддерживаются mp3, ogg, flac и wav.",
                    )
                    .color(c32(theme.text_muted)),
                );
                ui.add_space(24.0);
            });
        });
        return;
    }

    let current_idx = app.queue.current_index();
    let current_path = app.player.current_path().map(Path::to_path_buf);
    let tracks: Vec<PathBuf> = app.queue.tracks().to_vec();
    let mut play: Option<usize> = None;
    let mut remove: Option<usize> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (i, path) in tracks.iter().enumerate() {
                let meta = app
                    .metas
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| TrackMeta::from_path(path));
                let is_selected = current_idx == Some(i);
                let is_loaded = current_path.as_deref() == Some(path.as_path());
                let bg = if is_selected {
                    c32a(theme.selection, 0.6)
                } else if i % 2 == 0 {
                    c32a(theme.widget_bg, 0.32)
                } else {
                    Color32::TRANSPARENT
                };
                let stroke = if is_selected {
                    Stroke::new(1.0_f32, c32a(theme.accent, 0.55))
                } else {
                    Stroke::NONE
                };
                Frame::new()
                    .fill(bg)
                    .stroke(stroke)
                    .corner_radius(7.0)
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{:>2}", i + 1))
                                    .small()
                                    .monospace()
                                    .color(c32(theme.text_muted)),
                            );
                            let title = if meta.artist.is_empty() {
                                meta.title.clone()
                            } else {
                                format!("{} — {}", meta.artist, meta.title)
                            };
                            let max_w = (ui.available_width() - 150.0).max(80.0);
                            let label = egui::Label::new(
                                RichText::new(title)
                                    .color(if is_selected {
                                        c32(theme.accent)
                                    } else {
                                        c32(theme.text)
                                    }),
                            )
                            .truncate()
                            .sense(Sense::click());
                            if ui.add_sized([max_w, 20.0], label).clicked() {
                                play = Some(i);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Удалить").clicked() {
                                    remove = Some(i);
                                }
                                let play_label = if is_loaded && app.player.is_playing() {
                                    "Играет"
                                } else {
                                    "Играть"
                                };
                                if ui.small_button(play_label).clicked() {
                                    play = Some(i);
                                }
                                if let Some(parent) = path.parent() {
                                    ui.label(
                                        RichText::new(
                                            parent
                                                .file_name()
                                                .map(|n| n.to_string_lossy().into_owned())
                                                .unwrap_or_default(),
                                        )
                                        .small()
                                        .color(c32(theme.text_muted)),
                                    );
                                }
                            });
                        });
                    });
                ui.add_space(3.0);
            }
        });

    if let Some(i) = remove {
        app.remove_queue_item(i);
    }
    if let Some(i) = play {
        app.play_index(i);
    }
}
