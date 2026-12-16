//! "Поиск" tab: online search via yt-dlp (YouTube Music / SoundCloud) and
//! honest stubs for Spotify / Яндекс Музыка.

use egui::{Align, Color32, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};
use mp_search::{Credentials, SearchResult, Source};

use crate::app::MusicPlayerApp;
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, primary_button};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.label(
                RichText::new("Онлайн-поиск")
                    .size(20.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "YouTube Music и SoundCloud ищутся через yt-dlp; скачанный файл сохраняется в XDG-кэш и играет локально.",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(10.0);

            if !app.search.ytdlp_available {
                card(&theme).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("yt-dlp не найден в PATH")
                            .strong()
                            .color(ui.visuals().warn_fg_color),
                    );
                    ui.label(
                        RichText::new(
                            "Онлайн-поиск и скачивание недоступны. Локальное воспроизведение, эффекты, тексты и темы работают как обычно. Установите yt-dlp (и ffmpeg для конвертации в mp3).",
                        )
                        .small()
                        .color(c32(theme.text_muted)),
                    );
                });
                ui.add_space(10.0);
            }

            // --- Source selector ---
            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    for source in Source::ALL {
                        let selected = app.search.source == source;
                        let label = RichText::new(source.label()).color(if selected {
                            c32(theme.on_accent)
                        } else {
                            c32(theme.text)
                        });
                        let button = egui::Button::new(label)
                            .fill(if selected {
                                c32(theme.accent)
                            } else {
                                c32a(theme.widget_bg, 0.85)
                            })
                            .stroke(Stroke::new(1.0_f32, c32(theme.border)));
                        if ui.add(button).clicked() {
                            app.search.source = source;
                            app.search.error = None;
                            app.search.results.clear();
                        }
                    }
                });
                let source = app.search.source;
                if source.is_stub() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(source.stub_note())
                            .small()
                            .color(ui.visuals().warn_fg_color),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let edit_width = (ui.available_width() - 120.0).max(140.0);
                    let edit = ui.add(
                        TextEdit::singleline(&mut app.search.query)
                            .desired_width(edit_width)
                            .hint_text("Исполнитель или название трека…"),
                    );
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let clicked = primary_button(ui, "Найти", &theme).clicked();
                    if (enter || clicked) && !app.search.loading {
                        app.start_search();
                    }
                });
                if app.search.loading {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(format!("Поиск: {}…", app.search.source.label()))
                                .color(c32(theme.text_muted)),
                        );
                    });
                }
                if let Some(error) = app.search.error.clone() {
                    ui.add_space(6.0);
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            });

            ui.add_space(10.0);

            if app.search.results.is_empty() {
                if !app.search.loading && app.search.error.is_none() {
                    card(&theme).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.add_space(18.0);
                            ui.label(
                                RichText::new("Введите запрос и нажмите «Найти»")
                                    .color(c32(theme.text_muted)),
                            );
                            ui.add_space(18.0);
                        });
                    });
                }
            } else {
                let results = app.search.results.clone();
                let downloading = app.search.downloading.clone();
                let mut to_download: Option<SearchResult> = None;
                for (i, result) in results.iter().enumerate() {
                    let busy_this = downloading.as_deref() == Some(result.url.as_str());
                    let any_busy = downloading.is_some();
                    Frame::new()
                        .fill(c32a(theme.panel_bg, 0.84 * theme.opacity))
                        .stroke(Stroke::new(1.0_f32, c32a(theme.border, 0.8)))
                        .corner_radius(9.0)
                        .inner_margin(Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let rgb = result.source.badge_rgb();
                                let badge_bg = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                Frame::new()
                                    .fill(badge_bg)
                                    .corner_radius(5.0)
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(result.source.short())
                                                .small()
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                    });
                                ui.label(
                                    RichText::new(format!("{:>2}.", i + 1))
                                        .small()
                                        .monospace()
                                        .color(c32(theme.text_muted)),
                                );
                                let meta = if let Some(secs) = result.duration_secs {
                                    format!(
                                        "{} · {}",
                                        if result.uploader.is_empty() {
                                            "—"
                                        } else {
                                            result.uploader.as_str()
                                        },
                                        crate::ui::format_time(secs)
                                    )
                                } else if result.uploader.is_empty() {
                                    String::new()
                                } else {
                                    result.uploader.clone()
                                };
                                ui.vertical(|ui| {
                                    let max_w = (ui.available_width() - 130.0).max(120.0);
                                    ui.add_sized(
                                        [max_w, 20.0],
                                        egui::Label::new(
                                            RichText::new(&result.title)
                                                .strong()
                                                .color(c32(theme.text)),
                                        )
                                        .truncate(),
                                    );
                                    if !meta.is_empty() {
                                        ui.add_sized(
                                            [max_w, 16.0],
                                            egui::Label::new(
                                                RichText::new(meta)
                                                    .small()
                                                    .color(c32(theme.text_muted)),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let text = if busy_this {
                                        "Скачивание…"
                                    } else {
                                        "Скачать и играть"
                                    };
                                    let button = egui::Button::new(
                                        RichText::new(text).color(c32(theme.on_accent)),
                                    )
                                    .fill(if any_busy {
                                        c32a(theme.accent, 0.45)
                                    } else {
                                        c32(theme.accent)
                                    })
                                    .stroke(Stroke::NONE);
                                    let resp = ui.add_enabled(!any_busy, button);
                                    if resp.clicked() {
                                        to_download = Some(result.clone());
                                    }
                                    if busy_this {
                                        ui.spinner();
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
                if let Some(result) = to_download {
                    app.start_download(&result);
                }
            }

            ui.add_space(10.0);
            egui::CollapsingHeader::new("Ключи API (Spotify / Яндекс Музыка)")
                .id_salt("search-credentials")
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Ключи хранятся в настройках (XDG config). Провайдеры — честные заглушки: поиск по ним не реализован.")
                            .small()
                            .color(c32(theme.text_muted)),
                    );
                    ui.add_space(4.0);
                    credentials_editor(ui, &mut app.search.credentials);
                });
        });
}

/// Reusable credential fields (also shown in the settings tab).
pub fn credentials_editor(ui: &mut Ui, credentials: &mut Credentials) {
    egui::Grid::new("credentials-grid")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label("Spotify Client ID");
            ui.add(
                TextEdit::singleline(&mut credentials.spotify_client_id)
                    .password(true)
                    .hint_text("client id"),
            );
            ui.end_row();

            ui.label("Spotify Client Secret");
            ui.add(
                TextEdit::singleline(&mut credentials.spotify_client_secret)
                    .password(true)
                    .hint_text("client secret"),
            );
            ui.end_row();

            ui.label("Spotify OAuth-токен");
            ui.add(
                TextEdit::singleline(&mut credentials.spotify_access_token)
                    .password(true)
                    .hint_text("access token"),
            );
            ui.end_row();

            ui.label("Яндекс OAuth-токен");
            ui.add(
                TextEdit::singleline(&mut credentials.yandex_token)
                    .password(true)
                    .hint_text("oauth token"),
            );
            ui.end_row();

            ui.label("Яндекс Client ID");
            ui.add(
                TextEdit::singleline(&mut credentials.yandex_client_id)
                    .password(true)
                    .hint_text("client id"),
            );
            ui.end_row();
        });
}
