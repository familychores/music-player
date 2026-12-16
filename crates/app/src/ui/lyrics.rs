//! "Текст" tab: synced karaoke (per-word and per-line) and plain lyrics.

use egui::{pos2, vec2, Align, Align2, Color32, FontId, Painter, Rect, Response, RichText, Sense, Ui};
use mp_lyrics::Lyrics;
use mp_theme::Theme;

use crate::app::{LyricsKind, MusicPlayerApp};
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    let position = app.player.position();

    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(
            RichText::new("Текст песни")
                .size(20.0)
                .strong()
                .color(c32(theme.text)),
        );
        if let Some(source) = &app.lyrics.source {
            crate::ui::chip(ui, source, &theme);
        }
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if ghost_button(ui, "Обновить с LRCLIB", &theme).clicked() {
                app.refresh_lyrics();
            }
        });
    });
    ui.add_space(10.0);

    if app.lyrics.loading {
        card(&theme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Поиск текста на LRCLIB…").color(c32(theme.text_muted)),
                );
            });
        });
        return;
    }

    let current = match &app.lyrics.kind {
        Some(LyricsKind::Synced(lyrics)) => lyrics.line_at(position),
        _ => None,
    };
    let line_changed = current != app.last_lyric_line;
    if line_changed {
        app.last_lyric_line = current;
    }

    match &app.lyrics.kind {
        Some(LyricsKind::Synced(lyrics)) => {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(36.0);
                    for i in 0..lyrics.lines.len() {
                        let is_current = current == Some(i);
                        let resp = draw_synced_line(ui, &theme, lyrics, i, position, is_current);
                        if is_current && line_changed {
                            resp.scroll_to_me(Some(Align::Center));
                        }
                        ui.add_space(8.0);
                    }
                    ui.add_space(48.0);
                });
        }
        Some(LyricsKind::Plain(lines)) => {
            let lines = lines.clone();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(24.0);
                    for line in &lines {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(line)
                                    .size(18.0)
                                    .color(c32(theme.text)),
                            );
                        });
                        ui.add_space(8.0);
                    }
                    ui.add_space(24.0);
                });
        }
        None => {
            lyrics_message(app, ui, &theme);
        }
    }
}

fn lyrics_message(app: &MusicPlayerApp, ui: &mut Ui, theme: &Theme) {
    card(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(26.0);
            let text = if let Some(status) = &app.lyrics.status {
                status.clone()
            } else if app.lyrics.path.is_none() {
                "Включите трек — текст подтянется из файла .lrc рядом с аудио или с LRCLIB.".to_string()
            } else {
                "Текст не найден.".to_string()
            };
            ui.label(RichText::new(text).size(16.0).color(c32(theme.text_muted)));
            ui.add_space(26.0);
        });
    });
}

/// Draws one synced line. Current lines use word timings when present,
/// otherwise a left-to-right karaoke fill.
fn draw_synced_line(
    ui: &mut Ui,
    theme: &Theme,
    lyrics: &Lyrics,
    index: usize,
    position: f64,
    is_current: bool,
) -> Response {
    let font_size = if is_current { 23.0 } else { 16.5 };
    let font = FontId::proportional(font_size);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, font_size + 22.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    let muted = c32a(theme.text_muted, 0.75);
    let accent = c32(theme.accent);
    let line = &lyrics.lines[index];
    let text = line.text.as_str();

    if is_current && !line.words.is_empty() {
        // Per-word karaoke coloring.
        let mut layouts = Vec::with_capacity(line.words.len());
        let mut total = 0.0_f32;
        for word in &line.words {
            let frac = if position < word.start {
                0.0
            } else if position >= word.end || word.end <= word.start {
                1.0
            } else {
                ((position - word.start) / (word.end - word.start)).clamp(0.0, 1.0) as f32
            };
            let color = c32(theme.text_muted.lerp(theme.accent, frac));
            let galley = painter.layout_no_wrap(word.text.clone(), font.clone(), color);
            total += galley.size().x;
            layouts.push((galley, color));
        }
        let mut x = rect.center().x - total / 2.0;
        let y = rect.center().y - font_size * 0.7;
        for (galley, color) in layouts {
            let w = galley.size().x;
            painter.galley(pos2(x, y), galley, color);
            x += w;
        }
    } else if is_current {
        let progress = lyrics.line_progress(index, position);
        paint_karaoke_text(&painter, rect, text, font, muted, accent, progress);
    } else {
        let upcoming = position <= lyrics.line_end(index);
        let color = if upcoming {
            c32a(theme.text, 0.82)
        } else {
            c32a(theme.text_muted, 0.7)
        };
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    }
    response
}

fn paint_karaoke_text(
    painter: &Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    base: Color32,
    accent: Color32,
    progress: f32,
) {
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), base);
    let size = galley.size();
    let pos = pos2(
        rect.center().x - size.x / 2.0,
        rect.center().y - size.y / 2.0,
    );
    painter.galley(pos, galley.clone(), base);
    let fill_w = progress.clamp(0.0, 1.0) * size.x;
    if fill_w > 0.5 {
        let clip = Rect::from_min_size(pos, vec2(fill_w, size.y + 4.0)).intersect(rect);
        if clip.width() > 0.0 {
            let accent_painter = painter.with_clip_rect(clip);
            let accent_galley = accent_painter.layout_no_wrap(text.to_string(), font, accent);
            accent_painter.galley(pos, accent_galley, accent);
        }
    }
}
