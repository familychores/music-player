//! Bundled UI fonts: Nunito (friendly rounded body font with Cyrillic) and
//! Comfortaa (soft geometric display face for titles). Both are embedded in
//! the binary from OFL-licensed assets under `assets/fonts/`.

use std::sync::Arc;

use egui::{Context, FontData, FontDefinitions, FontFamily};

/// Family name used for display headings (`ui::display_family`).
pub const DISPLAY_FAMILY: &str = "display";

const NUNITO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Nunito-Regular.ttf");
const COMFORTAA_REGULAR: &[u8] = include_bytes!("../assets/fonts/Comfortaa-Regular.ttf");

/// Installs the bundled fonts into the egui context.
pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "nunito".to_owned(),
        Arc::new(FontData::from_static(NUNITO_REGULAR)),
    );
    fonts.font_data.insert(
        "comfortaa".to_owned(),
        Arc::new(FontData::from_static(COMFORTAA_REGULAR)),
    );

    // Primary UI font, with egui's built-in fallbacks kept for emoji/symbols.
    if let Some(proportional) = fonts.families.get_mut(&FontFamily::Proportional) {
        proportional.insert(0, "nunito".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name(Arc::from(DISPLAY_FAMILY)),
        vec!["comfortaa".to_owned(), "nunito".to_owned()],
    );
    ctx.set_fonts(fonts);
}
