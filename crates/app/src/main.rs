//! Music Player — Linux desktop app (eframe/egui).
//!
//! Local playback (kira), vf_audio-fx effects, LRC lyrics + LRCLIB, themes and
//! backgrounds, pixel-art cat, overlay viewport, online search and settings.

mod app;
mod background;
mod browser;
mod settings;
mod theme_ext;
mod ui;
mod workers;

use app::MusicPlayerApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Music Player")
            .with_app_id("music-player")
            .with_inner_size([1110.0, 730.0])
            .with_min_inner_size([860.0, 580.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Music Player",
        options,
        Box::new(|cc| Ok(Box::new(MusicPlayerApp::new(cc)))),
    )
}
