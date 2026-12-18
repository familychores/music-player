//! Bundled artwork for the "Вьетнамская свинка" theme.
//!
//! The original photo is embedded into the binary and extracted once into the
//! XDG cache directory so the regular background renderer (which works with
//! file paths) can load and scale it in its worker thread.

use std::path::{Path, PathBuf};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use mp_theme::Background;

/// Embedded photo of an adult fat Vietnamese pig (960x720 JPEG).
/// Source: "Lợn ỉ" by Hector Garcia, CC BY-SA 2.0, via Wikimedia Commons.
pub const PIG_IMAGE_BYTES: &[u8] = include_bytes!("../assets/vietnam-pig.jpg");
/// File name used in the cache directory.
pub const PIG_FILENAME: &str = "vietnam-pig.jpg";
/// Slight dim so glass panels and text stay readable over the photo.
const PIG_DIM: f32 = 0.32;

/// Directory for cached theme artwork (`$XDG_CACHE_HOME/music-player`).
pub fn cache_dir() -> PathBuf {
    directories::ProjectDirs::from("io", "MusicPlayer", "music-player")
        .map(|d| d.cache_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("music-player-cache"))
}

/// Whether `path` points at the cached pig artwork managed by the app.
pub fn is_pig_cache_path(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == PIG_FILENAME)
        && path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|parent| parent == "music-player")
}

fn ensure_in(dir: &Path) -> Result<PathBuf, String> {
    let path = dir.join(PIG_FILENAME);
    if std::fs::read(&path)
        .map(|bytes| bytes == PIG_IMAGE_BYTES)
        .unwrap_or(false)
    {
        return Ok(path);
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Не удалось создать каталог {}: {e}", dir.display()))?;
    let tmp = dir.join(format!("{PIG_FILENAME}.tmp"));
    std::fs::write(&tmp, PIG_IMAGE_BYTES)
        .map_err(|e| format!("Не удалось записать {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path)
        .map_err(|e| format!("Не удалось сохранить {}: {e}", path.display()))?;
    Ok(path)
}

/// Extracts the embedded photo into the cache directory (idempotent) and
/// returns its path.
pub fn ensure_pig_image() -> Result<PathBuf, String> {
    ensure_in(&cache_dir())
}

/// Background description for the pig theme.
pub fn pig_background() -> Result<Background, String> {
    Ok(Background::Image {
        path: ensure_pig_image()?,
        dim: PIG_DIM,
        blur: 0.0,
    })
}

/// Decodes the embedded photo into an egui image (for the theme card preview).
pub fn pig_color_image() -> Result<ColorImage, String> {
    let decoded = image::load_from_memory(PIG_IMAGE_BYTES)
        .map_err(|e| format!("Не удалось декодировать фото темы: {e}"))?;
    let rgba = decoded.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

/// Uploads the pig preview texture.
pub fn pig_preview_texture(ctx: &Context) -> Option<TextureHandle> {
    let image = pig_color_image().ok()?;
    Some(ctx.load_texture("vietnam-pig-preview", image, TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_pig_photo_decodes() {
        let image = pig_color_image().unwrap();
        assert_eq!(image.size, [960, 720]);
        assert_eq!(image.pixels.len(), 960 * 720);
    }

    #[test]
    fn extraction_is_idempotent_and_repairs_truncated_files() {
        let dir = std::env::temp_dir().join(format!("mp-pig-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = ensure_in(&dir).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), PIG_IMAGE_BYTES);
        std::fs::write(&first, b"broken").unwrap();
        let second = ensure_in(&dir).unwrap();
        assert_eq!(second, first);
        assert_eq!(std::fs::read(&second).unwrap(), PIG_IMAGE_BYTES);
        assert!(is_pig_cache_path(Path::new(
            "/home/u/.cache/music-player/vietnam-pig.jpg"
        )));
        assert!(!is_pig_cache_path(Path::new("/tmp/vietnam-pig.jpg")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
