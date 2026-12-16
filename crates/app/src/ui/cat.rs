//! "Кот" tab: procedural 16x16 pixel-art cat dancing to the track tempo.

use egui::{pos2, vec2, Align2, CornerRadius, FontId, Rect, RichText, Sense, Ui};
use mp_cat::{mood_for, Mood, Palette};
use mp_theme::{Rgba, Theme};

use crate::app::MusicPlayerApp;
use crate::theme_ext::{c32, c32a};
use crate::ui::card;

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();
    let mood = mood_for(app.bpm);

    // Advance the pixel animation on real frame time and wake up exactly when
    // the next frame change is due.
    let dt = ui.ctx().input(|i| i.stable_dt);
    app.cat_animator.advance(dt);
    let wait = app.cat_animator.next_change_in(mood);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f32(wait.clamp(0.02, 1.0)));

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.label(
                RichText::new("Кот")
                    .size(20.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Пиксельный кот нарисован кодом (спрайты 16×16, без картинок) и танцует под темп текущего трека.",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(10.0);

            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let stage_size = vec2(ui.available_width().min(520.0), 330.0);
                let (rect, _) = ui.allocate_exact_size(stage_size, Sense::hover());
                let painter = ui.painter_at(rect);

                // Stage backdrop: soft glow + floor shadow.
                let center = rect.center();
                let glow = Rect::from_center_size(center, vec2(stage_size.x * 0.86, stage_size.y * 0.86));
                painter.rect_filled(
                    glow,
                    CornerRadius::same(18),
                    c32a(theme.window_bg_alt, 0.45),
                );
                painter.rect_filled(
                    Rect::from_center_size(
                        pos2(center.x, rect.bottom() - 38.0),
                        vec2(stage_size.x * 0.42, 12.0),
                    ),
                    CornerRadius::same(6),
                    c32a(theme.border, 0.35),
                );

                let palette = themed_palette(&theme);
                let cat_rect = Rect::from_center_size(center, vec2(240.0, 240.0));
                app.cat_animator
                    .draw_with_palette(&painter, cat_rect, mood, &palette);

                // Mood caption painted at the top of the stage.
                painter.text(
                    pos2(center.x, rect.top() + 22.0),
                    Align2::CENTER_CENTER,
                    mood_caption(mood),
                    FontId::proportional(15.0),
                    c32(theme.text),
                );
            });

            ui.add_space(10.0);

            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Темп").strong().color(c32(theme.text)));
                    ui.add_space(8.0);
                    if let Some(bpm) = app.bpm {
                        ui.label(
                            RichText::new(format!("{bpm:.0} BPM"))
                                .strong()
                                .color(c32(theme.accent)),
                        );
                    } else if app.bpm_analyzing {
                        ui.spinner();
                        ui.label(
                            RichText::new("Определяю темп…")
                                .color(c32(theme.text_muted)),
                        );
                    } else {
                        ui.label(
                            RichText::new("не определён")
                                .color(c32(theme.text_muted)),
                        );
                    }
                });
                if app.bpm.is_none() && !app.bpm_analyzing {
                    ui.label(
                        RichText::new(
                            "Включите трек с ритмом — кот сам выберет танец по оценке BPM.",
                        )
                        .small()
                        .color(c32(theme.text_muted)),
                    );
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                for (entry_mood, range, description) in [
                    (Mood::Idle, "без музыки", "Сидит и моргает"),
                    (Mood::Slow, "< 80 BPM", "Плавно покачивается"),
                    (Mood::Caramelldansen, "80–140 BPM", "Карамельдансен: лапки вверх, прыгает влево-вправо"),
                    (Mood::Fast, "≥ 140 BPM", "Быстро прыгает"),
                ] {
                    let active = entry_mood == mood;
                    let marker = if active { "●" } else { "○" };
                    let color = if active {
                        c32(theme.accent)
                    } else {
                        c32(theme.text_muted)
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(marker).color(color));
                        let text = RichText::new(format!("{range} — {description}")).color(color);
                        ui.label(if active { text.strong() } else { text });
                    });
                }
            });
        });
}

fn mood_caption(mood: Mood) -> &'static str {
    match mood {
        Mood::Idle => "Кот отдыхает",
        Mood::Slow => "Плавные покачивания",
        Mood::Caramelldansen => "Карамельдансен!",
        Mood::Fast => "Быстрые прыжки!",
    }
}

fn themed_palette(theme: &Theme) -> Palette {
    let dark = theme.border.lerp(Rgba::rgb(0, 0, 0), 0.55);
    Palette {
        outline: c32(dark),
        fur: c32(theme.accent),
        belly: c32(theme.text),
        pink: c32(Rgba::rgb(255, 143, 163)),
        eye: c32(dark),
    }
}
