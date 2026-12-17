//! Player tab (vinyl, now playing, controls), playlist sidebar and mini player.

use std::f32::consts::TAU;

use egui::epaint::Vertex;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    pos2, vec2, Align, Color32, FontId, Layout, Mesh, Painter, Rect, RichText, ScrollArea, Sense,
    Shape, Stroke, StrokeKind, TextureHandle, Ui,
};

use crate::app::{MusicPlayerApp, TrackMeta};
use crate::theme_ext::{c32, c32a};
use crate::ui::{self, card, chip, cover_uv, ghost_button, icon_button, paint_tile, Icon};

/// Main "Плеер" tab: big glass card with the spinning vinyl and transport.
pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    let display_track = app.display_track();
    let cover_path = display_track
        .as_deref()
        .and_then(|track| app.cover_for_track(track));
    let texture = app.cover_art.ensure(ui.ctx(), cover_path.as_deref());
    let cover_error = app.cover_art.error.clone();

    let has_track = app.has_track();
    let has_selection = display_track.is_some();
    let playing = app.is_playing();
    let preparing = app.preparing;
    let position = app.display_position();
    let duration = app.display_duration();
    let meta = display_meta(app, display_track.as_deref());
    let title = if meta.title.is_empty() {
        "Ничего не играет".to_string()
    } else {
        meta.title.clone()
    };
    let artist = if meta.artist.is_empty() {
        if has_selection {
            "Неизвестный исполнитель".to_string()
        } else {
            "Добавьте трек из плейлиста или перетащите файлы в окно".to_string()
        }
    } else {
        meta.artist.clone()
    };

    card(&theme).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height((ui.available_height() - 2.0).max(320.0));
        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                if playing {
                    ui.painter().circle_filled(dot.center(), 4.0, c32(theme.accent));
                } else {
                    ui.painter().circle_stroke(
                        dot.center(),
                        3.0,
                        Stroke::new(1.2_f32, c32a(theme.text_muted, 0.8)),
                    );
                }
                ui.label(
                    RichText::new("СЕЙЧАС ИГРАЕТ")
                        .small()
                        .strong()
                        .color(c32(theme.accent)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if preparing {
                        ui.spinner();
                        ui.label(
                            RichText::new("Обработка…")
                                .small()
                                .color(c32(theme.text_muted)),
                        );
                    } else if app.fx_draft.is_active() {
                        chip(ui, "Эффекты включены", &theme);
                    } else {
                        chip(ui, "Чистый звук", &theme);
                    }
                });
            });

            ui.add_space(4.0);
            let avail_h = ui.available_height();
            let avail_w = ui.available_width();
            let size = (avail_w * 0.52)
                .min((avail_h - 262.0).max(150.0))
                .clamp(150.0, 330.0);
            let (disc_rect, _) = ui.allocate_exact_size(vec2(size + 36.0, size + 36.0), Sense::hover());
            paint_vinyl(
                ui.painter(),
                disc_rect,
                size,
                &theme,
                app.vinyl_angle,
                playing,
                texture.as_ref(),
                ui.input(|i| i.time) as f32,
                app.vinyl_velocity,
            );

            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&title)
                        .size(27.0)
                        .strong()
                        .color(c32(theme.text)),
                )
                .truncate(),
            );
            ui.add(
                egui::Label::new(RichText::new(&artist).size(15.0).color(c32(theme.text_muted)))
                    .truncate(),
            );

            ui.add_space(12.0);
            let time_w = 46.0;
            ui.horizontal(|ui| {
                let bar_w = (ui.available_width() - time_w * 2.0 - 20.0).max(120.0);
                ui.allocate_ui_with_layout(
                    vec2(time_w, 22.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(ui::format_time(position))
                                .small()
                                .monospace()
                                .color(c32(theme.text_muted)),
                        );
                    },
                );
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(
                    vec2(bar_w, 22.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if let Some(target) = ui::seek_bar(ui, position, duration, &theme) {
                            app.seek_to(target);
                        }
                    },
                );
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(
                    vec2(time_w, 22.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(ui::format_time(duration))
                                .small()
                                .monospace()
                                .color(c32(theme.text_muted)),
                        );
                    },
                );
            });

            ui.add_space(8.0);
            let has_queue = !app.queue.is_empty();
            ui.horizontal(|ui| {
                let total_w = 38.0 + 46.0 + 66.0 + 46.0 + 38.0 + 4.0 * 10.0;
                let pad = ((ui.available_width() - total_w) * 0.5).max(0.0);
                ui.add_space(pad);
                if icon_button(ui, Icon::Shuffle, 38.0, &theme, false, has_queue)
                    .on_hover_text("Перемешать плейлист")
                    .clicked()
                {
                    app.shuffle_queue();
                }
                ui.add_space(10.0);
                if icon_button(ui, Icon::Prev, 46.0, &theme, false, has_queue).clicked() {
                    app.prev();
                }
                ui.add_space(10.0);
                let main_icon = if playing { Icon::Pause } else { Icon::Play };
                if icon_button(ui, main_icon, 66.0, &theme, true, has_track || has_queue)
                    .on_hover_text("Пробел — играть / пауза")
                    .clicked()
                {
                    app.toggle_play();
                }
                ui.add_space(10.0);
                if icon_button(ui, Icon::Next, 46.0, &theme, false, has_queue).clicked() {
                    app.next();
                }
                ui.add_space(10.0);
                if icon_button(ui, Icon::Repeat, 38.0, &theme, app.repeat, true)
                    .on_hover_text("Повторять текущий трек")
                    .clicked()
                {
                    app.repeat = !app.repeat;
                }
                ui.add_space(pad);
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let buttons_w = 420.0;
                let pad = ((ui.available_width() - buttons_w) * 0.5).max(0.0);
                ui.add_space(pad);
                if ghost_button(ui, "Добавить файлы", &theme).clicked() {
                    app.open_browser();
                }
                ui.add_space(4.0);
                if ghost_button(ui, "Обложка…", &theme)
                    .on_hover_text("Выбрать картинку для текущего трека (PNG / JPEG / GIF)")
                    .clicked()
                {
                    app.pick_cover();
                }
                ui.add_space(4.0);
                if ghost_button(ui, "Убрать обложку", &theme).clicked() {
                    app.clear_current_cover();
                }
                ui.add_space(4.0);
                if ghost_button(ui, "Стоп", &theme).clicked() {
                    app.stop_playback();
                }
            });

            if let Some(error) = cover_error {
                ui.add_space(4.0);
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
    });
}

/// Metadata for the track currently shown (loaded metadata while it plays,
/// otherwise derived from the highlighted playlist entry).
fn display_meta(app: &MusicPlayerApp, track: Option<&std::path::Path>) -> TrackMeta {
    if app.has_track() && !app.meta.title.is_empty() {
        return app.meta.clone();
    }
    match track {
        Some(path) => app
            .metas
            .get(path)
            .cloned()
            .unwrap_or_else(|| TrackMeta::from_path(path)),
        None => TrackMeta::default(),
    }
}

/// Paints the spinning vinyl record with cover art as the center label.
#[allow(clippy::too_many_arguments)]
fn paint_vinyl(
    painter: &Painter,
    rect: Rect,
    size: f32,
    theme: &mp_theme::Theme,
    angle: f32,
    playing: bool,
    texture: Option<&TextureHandle>,
    time: f32,
    velocity: f32,
) {
    let c = rect.center();
    let radius = size * 0.5;
    let glow_phase = 0.5 + 0.5 * (time * 2.2).sin();
    let energy = (velocity.abs() / (TAU / 1.8)).clamp(0.0, 1.0);

    // Breathing accent halo behind the disc (stronger while spinning).
    for i in (1..=6).rev() {
        let spread = radius + i as f32 * 4.0;
        let alpha = if playing {
            0.055 * (1.0 - i as f32 / 8.0) * (0.65 + 0.35 * glow_phase)
        } else {
            0.018 * (1.0 - i as f32 / 8.0)
        };
        painter.circle_filled(c, spread, c32a(theme.accent, alpha));
    }
    // Soft drop shadow and the black record body.
    painter.circle_filled(
        c + vec2(0.0, radius * 0.05),
        radius * 1.005,
        Color32::from_black_alpha(95),
    );
    painter.circle_filled(c, radius, Color32::from_rgb(0x0A, 0x09, 0x12));
    painter.circle_stroke(
        c,
        radius - 1.0,
        Stroke::new(1.5_f32, c32a(theme.text, 0.10)),
    );
    painter.circle_stroke(
        c,
        radius - 4.0,
        Stroke::new(1.0_f32, c32a(theme.accent, 0.22 + 0.20 * energy)),
    );

    // Grooves.
    for i in 1..=9 {
        let groove_r = radius * (0.50 + 0.048 * i as f32);
        let alpha = if i % 2 == 0 { 14 } else { 8 };
        painter.circle_stroke(c, groove_r, Stroke::new(1.0_f32, Color32::from_white_alpha(alpha)));
    }

    // Static light sheen on the record surface (two soft wedges).
    let sheen = |start: f32, span: f32, alpha: u8, r_in: f32, r_out: f32| {
        let steps = 16usize;
        let mut mesh = Mesh::default();
        for k in 0..=steps {
            let a = start + span * k as f32 / steps as f32;
            let (sin, cos) = a.sin_cos();
            mesh.colored_vertex(c + vec2(cos, sin) * r_in, Color32::from_white_alpha(0));
            mesh.colored_vertex(c + vec2(cos, sin) * r_out, Color32::from_white_alpha(alpha));
            if k > 0 {
                let base = (k as u32 - 1) * 2;
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 3, base + 2);
            }
        }
        painter.add(Shape::mesh(mesh));
    };
    let grooved_in = radius * 0.50;
    let grooved_out = radius * 0.95;
    sheen(-2.55 + angle * 0.0, 0.50, 22, grooved_in, grooved_out);
    sheen(0.75, 0.30, 12, grooved_in, grooved_out);
    sheen(2.30, 0.18, 9, grooved_in, grooved_out);

    // Center label with cover art (rotates with `angle`).
    let label_r = radius * 0.375;
    if let Some(texture) = texture {
        let uv_rect = cover_uv(vec2(1.0, 1.0), texture.size_vec2());
        let mut mesh = Mesh::with_texture(texture.id());
        mesh.vertices.push(Vertex {
            pos: c,
            uv: uv_rect.center(),
            color: Color32::WHITE,
        });
        const SEGMENTS: usize = 72;
        for i in 0..=SEGMENTS {
            let a = i as f32 / SEGMENTS as f32 * TAU + angle;
            let (sin, cos) = a.sin_cos();
            mesh.vertices.push(Vertex {
                pos: c + vec2(cos, sin) * label_r,
                uv: pos2(
                    uv_rect.left() + (0.5 + 0.5 * cos) * uv_rect.width(),
                    uv_rect.top() + (0.5 + 0.5 * sin) * uv_rect.height(),
                ),
                color: Color32::WHITE,
            });
        }
        for i in 0..SEGMENTS {
            mesh.indices
                .extend_from_slice(&[0, (i + 1) as u32, (i + 2) as u32]);
        }
        painter.add(Shape::mesh(mesh));
    } else {
        let inner = c32(theme.accent.lerp(theme.window_bg_alt, 0.30));
        let outer = c32(theme.accent.lerp(theme.on_accent, 0.10));
        let mut mesh = Mesh::default();
        mesh.colored_vertex(c, outer);
        const SEGMENTS: usize = 48;
        for i in 0..=SEGMENTS {
            let a = i as f32 / SEGMENTS as f32 * TAU + angle;
            let (sin, cos) = a.sin_cos();
            mesh.colored_vertex(c + vec2(cos, sin) * label_r, inner);
        }
        for i in 0..SEGMENTS {
            mesh.add_triangle(0, (i + 1) as u32, (i + 2) as u32);
        }
        painter.add(Shape::mesh(mesh));
        // Rotating spokes make the spin visible without cover art.
        for i in 0..12 {
            let a = angle + i as f32 * TAU / 12.0;
            let (sin, cos) = a.sin_cos();
            let dir = vec2(cos, sin);
            painter.line_segment(
                [
                    c + dir * label_r * 0.56,
                    c + dir * label_r * 0.88,
                ],
                Stroke::new(
                    (size * 0.012).max(1.5),
                    c32a(theme.on_accent, if i % 3 == 0 { 0.75 } else { 0.38 }),
                ),
            );
        }
        let badge = c + vec2(0.0, 0.0);
        painter.circle_filled(badge, label_r * 0.30, c32(theme.on_accent));
        ui::paint_icon(
            painter,
            Rect::from_center_size(badge, vec2(label_r * 0.38, label_r * 0.38)),
            Icon::Music,
            c32(theme.accent),
        );
    }

    // Label ring, rotating index marker in the groove area, and spindle hole.
    painter.circle_stroke(c, label_r + 2.0, Stroke::new(2.0_f32, c32(theme.accent)));
    painter.circle_stroke(c, label_r, Stroke::new(1.0_f32, Color32::from_black_alpha(110)));
    let marker_a = angle - std::f32::consts::FRAC_PI_2;
    let marker = c + vec2(marker_a.cos(), marker_a.sin()) * radius * 0.965;
    painter.circle_filled(marker, (radius * 0.018).max(2.0), c32(theme.accent));
    painter.circle_filled(c, radius * 0.032, c32(theme.window_bg));
    painter.circle_stroke(c, radius * 0.032, Stroke::new(1.0_f32, c32a(theme.text, 0.4)));

    // Orbiting accent dot just outside the disc while playing.
    if playing {
        let orbit_a = time * 1.25;
        let orbit = c + vec2(orbit_a.cos(), orbit_a.sin()) * (radius + 12.0);
        painter.circle_filled(orbit, 7.0, c32a(theme.accent, 0.22));
        painter.circle_filled(orbit, 3.0, c32(theme.accent));
    }
}

/// Left sidebar: playlist with clickable rows, add/clear buttons and summary.
pub fn playlist(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    let tracks = app.queue.tracks().to_vec();
    let selected = app.queue.current_index();
    let playing_path = app.current_track();
    let total_duration = app.display_duration();
    let has_playing_duration = app.has_track() && total_duration > 0.0;

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(
            RichText::new("ПЛЕЙЛИСТ")
                .small()
                .strong()
                .color(c32(theme.accent)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(14.0);
            chip(ui, &tracks_label(tracks.len()), &theme);
        });
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        if ui::primary_button(ui, "Добавить", &theme)
            .on_hover_text("Открыть файлы (Ctrl+O)")
            .clicked()
        {
            app.open_browser();
        }
        if ui::ghost_button(ui, "Очистить", &theme).clicked() && !tracks.is_empty() {
            app.clear_queue();
        }
    });
    ui.add_space(8.0);

    let mut play: Option<usize> = None;
    let mut remove: Option<usize> = None;
    let list_height = (ui.available_height() - 58.0).max(80.0);
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(list_height)
        .show(ui, |ui| {
            ui.add_space(2.0);
            if tracks.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    ui.label(
                        RichText::new("Плейлист пуст")
                            .strong()
                            .color(c32(theme.text)),
                    );
                    ui.label(
                        RichText::new("Нажмите «Добавить» или перетащите mp3, ogg, flac, wav в окно.")
                            .small()
                            .color(c32(theme.text_muted)),
                    );
                });
                return;
            }
            for (i, path) in tracks.iter().enumerate() {
                let meta = app
                    .metas
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| TrackMeta::from_path(path));
                let is_current = playing_path.as_deref() == Some(path.as_path());
                let is_selected = selected == Some(i);
                let cover_path = app.cover_for_track(path);
                let texture = cover_path
                    .as_deref()
                    .and_then(|p| app.thumbs.get(ui.ctx(), p));

                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    let width = (ui.available_width() - 10.0).max(60.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(width, 56.0), Sense::click());
                    let hovered = resp.hovered();
                    let painter = ui.painter().with_clip_rect(rect);
                    let remove_rect = Rect::from_center_size(
                        pos2(rect.right() - 20.0, rect.center().y),
                        vec2(24.0, 24.0),
                    );

                    let bg = if is_current {
                        c32a(theme.selection, 0.34)
                    } else if is_selected {
                        c32a(theme.widget_bg, 0.72)
                    } else if hovered {
                        c32a(theme.widget_hover, 0.52)
                    } else {
                        Color32::TRANSPARENT
                    };
                    painter.rect_filled(rect, 14.0, bg);
                    if is_current {
                        painter.rect_stroke(
                            rect,
                            14.0,
                            Stroke::new(1.0_f32, c32a(theme.accent, 0.40)),
                            StrokeKind::Inside,
                        );
                        let bar = Rect::from_center_size(
                            pos2(rect.left() + 1.5, rect.center().y),
                            vec2(3.0, 28.0),
                        );
                        painter.rect_filled(bar, 2.0, c32(theme.accent));
                    }

                    let thumb_rect = Rect::from_min_size(
                        pos2(rect.left() + 12.0, rect.center().y - 20.0),
                        vec2(40.0, 40.0),
                    );
                    paint_tile(
                        &painter,
                        thumb_rect,
                        10.0,
                        texture.as_ref(),
                        &theme,
                        is_current,
                    );

                    let text_x = rect.left() + 62.0;
                    let right_reserve = if hovered { 40.0 } else { 34.0 };
                    let max_text_w = (rect.right() - text_x - right_reserve).max(30.0);
                    let title = if meta.title.is_empty() {
                        path.file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    } else {
                        meta.title.clone()
                    };
                    paint_truncated(
                        &painter,
                        pos2(text_x, rect.center().y - 19.0),
                        max_text_w,
                        &title,
                        FontId::proportional(13.5),
                        if is_current {
                            c32(theme.accent)
                        } else {
                            c32(theme.text)
                        },
                    );
                    let artist = if meta.artist.is_empty() {
                        "—".to_string()
                    } else {
                        meta.artist.clone()
                    };
                    paint_truncated(
                        &painter,
                        pos2(text_x, rect.center().y + 1.0),
                        max_text_w,
                        &artist,
                        FontId::proportional(11.5),
                        c32(theme.text_muted),
                    );

                    if hovered {
                        painter.circle_filled(
                            remove_rect.center(),
                            12.0,
                            c32a(theme.widget_hover, 0.95),
                        );
                        ui::paint_icon(
                            &painter,
                            remove_rect.shrink(6.0),
                            Icon::Close,
                            c32a(theme.text, 0.85),
                        );
                    } else if is_current {
                        let duration = app.display_duration();
                        if duration > 0.0 {
                            painter.text(
                                pos2(rect.right() - 12.0, rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                ui::format_time(duration),
                                FontId::monospace(10.5),
                                c32a(theme.accent, 0.9),
                            );
                        }
                    } else if let Some(duration) = app.durations.get(path) {
                        painter.text(
                            pos2(rect.right() - 12.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            ui::format_time(*duration),
                            FontId::monospace(10.5),
                            c32a(theme.text_muted, 0.8),
                        );
                    } else {
                        painter.text(
                            pos2(rect.right() - 12.0, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            format!("{:02}", i + 1),
                            FontId::monospace(10.5),
                            c32a(theme.text_muted, 0.7),
                        );
                    }

                    if resp.clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            if hovered && remove_rect.contains(pos) {
                                remove = Some(i);
                            } else {
                                play = Some(i);
                            }
                        } else {
                            play = Some(i);
                        }
                    }
                });
                ui.add_space(4.0);
            }
        });

    ui.add_space(4.0);
    let sep = Rect::from_min_size(
        pos2(ui.min_rect().left() + 14.0, ui.cursor().top()),
        vec2((ui.available_width() - 28.0).max(10.0), 1.0),
    );
    ui.painter()
        .rect_filled(sep, 0.5, c32a(theme.border, 0.55));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(
            RichText::new(format!("Всего треков: {}", tracks.len()))
                .small()
                .color(c32(theme.text_muted)),
        );
        if has_playing_duration {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(14.0);
                ui.label(
                    RichText::new(format!("Текущий: {}", ui::format_time(total_duration)))
                        .small()
                        .color(c32(theme.text_muted)),
                );
            });
        }
    });
    ui.add_space(10.0);

    if let Some(i) = remove {
        app.remove_queue_item(i);
    }
    if let Some(i) = play {
        app.play_index(i);
    }
}

/// Paints a single truncated line of text.
fn paint_truncated(
    painter: &Painter,
    pos: egui::Pos2,
    max_width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font.clone(), color);
    job.wrap = TextWrapping::truncate_at_width(max_width.max(8.0));
    let galley = painter.layout_job(job);
    let height = font.size + 4.0;
    painter.galley(pos + vec2(0.0, (height - galley.size().y) * 0.5), galley, color);
}

/// Bottom mini player bar: cover, track info, waveform seek bar, volume.
pub fn mini_bar(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    let track = app.display_track();
    let cover_path = track.as_deref().and_then(|p| app.cover_for_track(p));
    let texture = cover_path
        .as_deref()
        .and_then(|p| app.thumbs.get(ui.ctx(), p));
    let has_track = track.is_some();
    let playing = app.is_playing();
    let position = app.display_position();
    let duration = app.display_duration();
    let meta = display_meta(app, track.as_deref());
    let title = if meta.title.is_empty() {
        "Ничего не играет".to_string()
    } else {
        meta.title.clone()
    };
    let artist = if meta.artist.is_empty() {
        if has_track {
            "Неизвестный исполнитель".to_string()
        } else {
            String::new()
        }
    } else {
        meta.artist.clone()
    };

    ui.horizontal(|ui| {
        let (cover_rect, cover_resp) =
            ui.allocate_exact_size(vec2(46.0, 46.0), Sense::click());
        paint_tile(
            ui.painter(),
            cover_rect,
            12.0,
            texture.as_ref(),
            &theme,
            playing,
        );
        if cover_resp.clicked() {
            app.tab = crate::app::Tab::Player;
        }
        ui.add_space(10.0);

        ui.allocate_ui_with_layout(
            vec2(164.0, 46.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&title)
                            .strong()
                            .color(if has_track {
                                c32(theme.text)
                            } else {
                                c32(theme.text_muted)
                            }),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(if artist.is_empty() {
                            if has_track {
                                "—"
                            } else {
                                ""
                            }
                        } else {
                            &artist
                        })
                        .small()
                        .color(c32(theme.text_muted)),
                    )
                    .truncate(),
                );
            },
        );
        ui.add_space(6.0);

        let wave_w = (ui.available_width() - 178.0).max(110.0);
        ui.allocate_ui_with_layout(
            vec2(wave_w, 46.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(ui::format_time(position))
                            .small()
                            .monospace()
                            .color(c32(theme.text_muted)),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(ui::format_time(duration))
                                .small()
                                .monospace()
                                .color(c32(theme.text_muted)),
                        );
                    });
                });
                if let Some(target) = ui::wave_seek_bar(ui, position, duration, &theme) {
                    app.seek_to(target);
                }
            },
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Icon::Expand, 32.0, &theme, false, true)
                .on_hover_text("Открыть вкладку «Плеер»")
                .clicked()
            {
                app.tab = crate::app::Tab::Player;
            }
            ui.add_space(2.0);
            let mut volume = app.player.volume();
            ui.spacing_mut().slider_width = 76.0;
            if ui
                .add(egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false))
                .on_hover_text("Громкость")
                .changed()
            {
                app.player.set_volume(volume);
            }
            let muted = app.player.is_muted();
            let mute_icon = if muted { Icon::Mute } else { Icon::Volume };
            if icon_button(ui, mute_icon, 30.0, &theme, false, true)
                .on_hover_text("Без звука")
                .clicked()
            {
                app.player.toggle_mute();
            }
        });
    });
}

/// Russian plural for the playlist counter chip.
fn tracks_label(count: usize) -> String {
    let (word, n) = match count % 100 {
        11..=14 => ("треков", count),
        _ => match count % 10 {
            1 => ("трек", count),
            2..=4 => ("трека", count),
            _ => ("треков", count),
        },
    };
    format!("{n} {word}")
}
