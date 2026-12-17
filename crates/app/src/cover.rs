//! Album art: manual per-track covers, auto-detected folder art and caches.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{Context, TextureHandle, TextureOptions};

/// Image file extensions accepted for covers, backgrounds and the picker.
pub const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "gif"];

/// Returns `true` if `path` has a supported image extension.
pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTENSIONS.iter().any(|s| s.eq_ignore_ascii_case(e)))
        .unwrap_or(false)
}

/// Resolves the cover image for a track: a manually chosen image wins, then
/// common cover file names next to the track, then `<track stem>.(png|jpg)`.
pub fn resolve_track_cover(track: &Path, manual: &HashMap<String, PathBuf>) -> Option<PathBuf> {
    if let Some(cover) = manual.get(&track.to_string_lossy().into_owned()) {
        if cover.is_file() {
            return Some(cover.clone());
        }
    }
    let dir = track.parent()?;
    for name in [
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "folder.jpg",
        "folder.jpeg",
        "folder.png",
        "front.jpg",
        "front.jpeg",
        "front.png",
        "album.jpg",
        "album.jpeg",
        "album.png",
    ] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let stem = track.file_stem()?;
    for ext in ["jpg", "jpeg", "png"] {
        let candidate = dir.join(stem).with_extension(ext);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Decodes an image to RGBA and downscales it to at most `max_size` on the
/// longer side. Returns `(size, rgba)`.
pub fn load_rgba_bounded(path: &Path, max_size: u32) -> Result<([usize; 2], Vec<u8>), String> {
    let image = image::open(path)
        .map_err(|e| format!("Не удалось открыть изображение {}: {e}", path.display()))?;
    let mut rgba = image.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 {
        return Err("Пустое изображение".to_string());
    }
    let longest = w.max(h);
    if longest > max_size {
        let scale = max_size as f32 / longest as f32;
        let nw = (w as f32 * scale).round().max(1.0) as u32;
        let nh = (h as f32 * scale).round().max(1.0) as u32;
        rgba = image::imageops::thumbnail(&rgba, nw, nh);
    }
    let (w, h) = (rgba.width(), rgba.height());
    Ok(([w as usize, h as usize], rgba.into_raw()))
}

/// Texture of the currently displayed cover (main vinyl artwork).
#[derive(Default)]
pub struct CoverArt {
    key: Option<Option<PathBuf>>,
    texture: Option<TextureHandle>,
    /// Last cover loading error.
    pub error: Option<String>,
}

impl CoverArt {
    /// Makes sure the texture matches `path` (or clears it for `None`).
    /// Returns the texture, if any.
    pub fn ensure(&mut self, ctx: &Context, path: Option<&Path>) -> Option<TextureHandle> {
        let wanted = path.map(Path::to_path_buf);
        if self.key.as_ref() != Some(&wanted) {
            self.key = Some(wanted.clone());
            self.texture = None;
            self.error = None;
            if let Some(path) = wanted {
                match load_rgba_bounded(&path, 1024) {
                    Ok((size, rgba)) => {
                        let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                        self.texture = Some(ctx.load_texture(
                            "track-cover",
                            image,
                            TextureOptions::LINEAR,
                        ));
                    }
                    Err(error) => self.error = Some(error),
                }
            }
        }
        self.texture.clone()
    }
}

/// Small cover thumbnails for playlist rows, keyed by image path.
#[derive(Default)]
pub struct ThumbCache {
    cache: HashMap<PathBuf, Option<TextureHandle>>,
}

impl ThumbCache {
    /// Returns a small (64 px) texture for `path`, decoding it on first use.
    pub fn get(&mut self, ctx: &Context, path: &Path) -> Option<TextureHandle> {
        if let Some(cached) = self.cache.get(path) {
            return cached.clone();
        }
        let texture = match load_rgba_bounded(path, 96) {
            Ok((size, rgba)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                Some(ctx.load_texture(
                    format!("thumb-{}", path.display()),
                    image,
                    TextureOptions::LINEAR,
                ))
            }
            Err(_) => None,
        };
        self.cache.insert(path.to_path_buf(), texture.clone());
        texture
    }

    /// Drops cached thumbnails (e.g. after settings reset).
    pub fn clear(&mut self) {
        self.cache.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_cover_wins_over_folder_art() {
        let dir = std::env::temp_dir().join(format!("mp-cover-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let track = dir.join("song.mp3");
        std::fs::write(&track, b"x").unwrap();
        assert_eq!(resolve_track_cover(&track, &HashMap::new()), None);

        let folder_cover = dir.join("cover.jpg");
        std::fs::write(&folder_cover, b"x").unwrap();
        assert_eq!(
            resolve_track_cover(&track, &HashMap::new()),
            Some(folder_cover.clone())
        );

        let manual = dir.join("my art.png");
        std::fs::write(&manual, b"x").unwrap();
        let map = HashMap::from([(track.to_string_lossy().into_owned(), manual.clone())]);
        assert_eq!(resolve_track_cover(&track, &map), Some(manual));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_extensions() {
        assert!(is_supported_image(Path::new("a.PNG")));
        assert!(is_supported_image(Path::new("a.jpeg")));
        assert!(is_supported_image(Path::new("a.gif")));
        assert!(!is_supported_image(Path::new("a.mp3")));
    }
}
