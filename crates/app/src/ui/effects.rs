//! "Эффекты" tab: gain, bass boost, speed presets, reverb, echo, 8D.

use egui::{RichText, ScrollArea, Ui};
use mp_audio::SpeedMode;

use crate::app::MusicPlayerApp;
use crate::theme_ext::{c32, c32a};
use crate::ui::{card, ghost_button};

pub fn show(app: &mut MusicPlayerApp, ui: &mut Ui) {
    let theme = app.theme.clone();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.label(
                RichText::new("Эффекты")
                    .size(24.0)
                    .strong()
                    .color(c32(theme.text)),
            );
            ui.label(
                RichText::new(
                    "Обработка идёт через vf_audio-fx. Трек пересчитывается в фоновом потоке — интерфейс не замирает, позиция и пауза сохраняются.",
                )
                .color(c32(theme.text_muted)),
            );
            ui.add_space(12.0);

            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let fx = &mut app.fx_draft;

                ui.label(
                    RichText::new("Скорость и высота")
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("speed-mode")
                    .selected_text(fx.speed.label())
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for mode in SpeedMode::ALL {
                            ui.selectable_value(&mut fx.speed, mode, mode.label());
                        }
                    });
                ui.label(
                    RichText::new(match fx.speed {
                        SpeedMode::Normal => "Исходный темп и высота тона.",
                        SpeedMode::Slow => "Темп 0.8× без изменения высоты тона.",
                        SpeedMode::SpeedUp => "Темп 1.25× без изменения высоты тона.",
                        SpeedMode::Nightcore => "Темп 1.25× и высота тона 1.25×.",
                    })
                    .small()
                    .color(c32(theme.text_muted)),
                );

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(RichText::new("Усиление").strong().color(c32(theme.text)));
                ui.add(
                    egui::Slider::new(&mut fx.gain, 0.0..=2.0)
                        .text("×")
                        .fixed_decimals(2),
                );
                ui.label(
                    RichText::new("1.00 — без изменений, выше — громче, ниже — тише (0…2).")
                        .small()
                        .color(c32(theme.text_muted)),
                );

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(
                    RichText::new("Тон и пространство")
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.add_space(4.0);
                ui.checkbox(
                    &mut fx.bass_boost,
                    "Bass boost — низкая полка +6 дБ ниже 120 Гц",
                );
                ui.checkbox(&mut fx.reverb, "Реверберация — концертный зал, wet 40%");
                ui.checkbox(&mut fx.echo, "Эхо — задержка 300 мс, обратная связь 35%");
                ui.checkbox(
                    &mut fx.eight_d,
                    "8D-звук — вращение стереопанорамы по кругу, 8 секунд на оборот",
                );
            });

            ui.add_space(10.0);

            card(&theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Цепочка обработки")
                        .strong()
                        .color(c32(theme.text)),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "SoundSource → stretch(tempo, pitch) → eq(bass_boost) → reverb(hall) → echo(300 мс) → gain → 8D (map)",
                    )
                    .monospace()
                    .small()
                    .color(c32(theme.text_muted)),
                );
                ui.add_space(4.0);
                let status = if app.preparing {
                    "Применяется в фоновом потоке…"
                } else if app.fx_draft.is_active() {
                    "Статус: эффекты активны."
                } else {
                    "Статус: эффекты выключены."
                };
                ui.label(RichText::new(status).small().color(c32a(theme.accent, 0.9)));
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ghost_button(ui, "Сбросить эффекты", &theme).clicked() {
                    app.fx_draft.reset();
                }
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
