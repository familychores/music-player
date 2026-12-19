//! Music Player — desktop app for Linux and Windows (eframe/egui).
//!
//! Local playback (kira), vf_audio-fx effects rendered in background threads,
//! minimalist space-inspired themes, PNG/JPEG/GIF backgrounds, manual track
//! covers with an animated spinning vinyl, overlay viewport and per-user
//! settings.

// Release builds on Windows are GUI apps: no console window behind the player.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod background;
mod browser;
mod cover;
mod download;
mod fonts;
mod image_picker;
mod settings;
mod theme_art;
mod theme_ext;
mod ui;
mod weather;
mod workers;

use app::MusicPlayerApp;

/// Application icon embedded as a 256 px PNG (rendered from the SVG icon).
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/music-player.png");

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Music Player")
        .with_app_id("music-player")
        .with_inner_size([1220.0, 780.0])
        .with_min_inner_size([980.0, 680.0])
        // Required for the ARGB GL config so the overlay viewport can be
        // truly transparent around its rounded card.
        .with_transparent(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(APP_ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Music Player",
        options,
        Box::new(|cc| Ok(Box::new(MusicPlayerApp::new(cc)))),
    )
}
