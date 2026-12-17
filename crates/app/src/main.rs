//! Music Player — Linux desktop app (eframe/egui).
//!
//! Local playback (kira), vf_audio-fx effects rendered in background threads,
//! minimalist space-inspired themes, PNG/JPEG/GIF backgrounds, manual track
//! covers with an animated spinning vinyl, overlay viewport and XDG settings.

mod app;
mod background;
mod browser;
mod cover;
mod image_picker;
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
            .with_inner_size([1220.0, 780.0])
            .with_min_inner_size([980.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Music Player",
        options,
        Box::new(|cc| Ok(Box::new(MusicPlayerApp::new(cc)))),
    )
}
