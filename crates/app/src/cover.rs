//! Album art: manual per-track covers, embedded artwork (ID3v2 APIC, FLAC
//! PICTURE, Ogg/Vorbis `METADATA_BLOCK_PICTURE`, MP4 `covr`), auto-detected
//! folder art and caches.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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
/// embedded artwork, then common cover file names next to the track, then
/// `<track stem>.(png|jpg)`.
///
/// Embedded artwork is extracted lazily and memoised; the cache key includes
/// the file size and modification time so replaced files are re-read.
#[derive(Default)]
pub struct EmbeddedCoverCache {
    resolved: HashMap<PathBuf, Option<PathBuf>>,
}

impl EmbeddedCoverCache {
    /// Returns the extracted embedded cover for `track`, if any.
    pub fn resolve(&mut self, track: &Path) -> Option<PathBuf> {
        if let Some(cached) = self.resolved.get(track) {
            return cached.clone();
        }
        let path = extract_embedded_cover(track);
        self.resolved.insert(track.to_path_buf(), path.clone());
        path
    }

    /// Forgets memoised results (e.g. after resetting settings).
    pub fn clear(&mut self) {
        self.resolved.clear();
    }
}

/// Resolves the cover image using a shared embedded-art cache.
pub fn resolve_track_cover_cached(
    track: &Path,
    manual: &HashMap<String, PathBuf>,
    embedded: &mut EmbeddedCoverCache,
) -> Option<PathBuf> {
    if let Some(cover) = manual.get(&track.to_string_lossy().into_owned()) {
        if cover.is_file() {
            return Some(cover.clone());
        }
    }
    if let Some(cover) = embedded.resolve(track) {
        return Some(cover);
    }
    resolve_folder_cover(track)
}

/// Resolves the cover image for a track (manual, embedded, then folder art).
#[cfg(test)]
pub fn resolve_track_cover(track: &Path, manual: &HashMap<String, PathBuf>) -> Option<PathBuf> {
    let mut embedded = EmbeddedCoverCache::default();
    resolve_track_cover_cached(track, manual, &mut embedded)
}

fn resolve_folder_cover(track: &Path) -> Option<PathBuf> {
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

/// Directory for extracted embedded artwork (`$XDG_CACHE_HOME/music-player/covers`).
fn embedded_cache_dir() -> PathBuf {
    directories::ProjectDirs::from("io", "MusicPlayer", "music-player")
        .map(|d| d.cache_dir().join("covers"))
        .unwrap_or_else(|| std::env::temp_dir().join("music-player-covers"))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Stable cache key for a track: path, size and modification time.
fn cover_cache_key(track: &Path) -> Option<String> {
    let meta = std::fs::metadata(track).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut key = Vec::with_capacity(track.as_os_str().len() + 24);
    key.extend_from_slice(track.to_string_lossy().as_bytes());
    key.extend_from_slice(&meta.len().to_le_bytes());
    key.extend_from_slice(&modified.to_le_bytes());
    let a = fnv1a(&key);
    // Mix the length in as well so two different inputs cannot collide trivially.
    let b = fnv1a(&key.iter().rev().copied().collect::<Vec<u8>>());
    Some(format!("{a:016x}{b:016x}"))
}

/// Reads at most `limit` bytes from the start of `track`.
fn read_head(track: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(track).ok()?;
    let mut buf = Vec::new();
    file.take(limit).read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        None
    } else {
        Some(buf)
    }
}

/// Extracts embedded artwork from `track` into the XDG cache (idempotent).
pub fn extract_embedded_cover(track: &Path) -> Option<PathBuf> {
    extract_embedded_cover_in(track, &embedded_cache_dir())
}

fn extract_embedded_cover_in(track: &Path, cache_dir: &Path) -> Option<PathBuf> {
    let key = cover_cache_key(track)?;
    let cached = cache_dir.join(format!("{key}.cover"));
    if cached.is_file() {
        return Some(cached);
    }
    let data = read_head(track, 16 * 1024 * 1024)?;
    let image_bytes = embedded_image_bytes(&data)?;
    // Only accept formats the `image` crate is built with.
    let format = image::guess_format(&image_bytes).ok()?;
    if !matches!(
        format,
        image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::Gif
    ) {
        return None;
    }
    std::fs::create_dir_all(cache_dir).ok()?;
    let tmp = cache_dir.join(format!("{key}.cover.tmp"));
    std::fs::write(&tmp, &image_bytes).ok()?;
    std::fs::rename(&tmp, &cached).ok()?;
    Some(cached)
}

/// Detects the container format and returns the first embedded picture.
fn embedded_image_bytes(data: &[u8]) -> Option<Vec<u8>> {
    if data.starts_with(b"ID3") {
        return extract_id3v2(data);
    }
    if data.starts_with(b"fLaC") {
        return extract_flac_picture(data);
    }
    if data.starts_with(b"OggS") {
        return extract_vorbis_picture(data);
    }
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WAVE") {
        return extract_wav_id3(data);
    }
    if data.len() > 12
        && (data.get(4..8) == Some(b"ftyp") || mp4_find_cover(data, 0, data.len(), 0).is_some())
    {
        return mp4_find_cover(data, 0, data.len(), 0);
    }
    None
}

fn syncsafe(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 4 || bytes.iter().any(|b| b & 0x80 != 0) {
        return None;
    }
    Some(
        (usize::from(bytes[0]) << 21)
            | (usize::from(bytes[1]) << 14)
            | (usize::from(bytes[2]) << 7)
            | usize::from(bytes[3]),
    )
}

/// Extracts the first APIC/PIC frame from an ID3v2 tag at the start of `data`.
fn extract_id3v2(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 10 || &data[..3] != b"ID3" {
        return None;
    }
    let version = data[3];
    if !(2..=4).contains(&version) {
        return None;
    }
    let flags = data[5];
    let tag_size = syncsafe(&data[6..10])?;
    let tag_end = (10 + tag_size).min(data.len());
    let mut pos = 10usize;
    if flags & 0x40 != 0 {
        // Extended header.
        if version == 4 {
            let ext = syncsafe(data.get(pos..pos + 4)?)?;
            pos += ext.max(4);
        } else {
            let ext = u32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?) as usize;
            pos += ext.saturating_add(4);
        }
    }
    while pos < tag_end {
        let (id, frame_size, header_len) = if version == 2 {
            if pos + 6 > tag_end {
                break;
            }
            let id = &data[pos..pos + 3];
            let size = (usize::from(data[pos + 3]) << 16)
                | (usize::from(data[pos + 4]) << 8)
                | usize::from(data[pos + 5]);
            (id, size, 6)
        } else {
            if pos + 10 > tag_end {
                break;
            }
            let id = &data[pos..pos + 4];
            let raw = data[pos + 4..pos + 8].try_into().ok()?;
            let size = if version == 4 {
                syncsafe(&data[pos + 4..pos + 8])?
            } else {
                u32::from_be_bytes(raw) as usize
            };
            (id, size, 10)
        };
        if id[0] == 0 {
            break; // padding
        }
        let body_start = pos + header_len;
        let body_end = body_start.saturating_add(frame_size).min(tag_end);
        if body_start >= body_end {
            break;
        }
        let body = &data[body_start..body_end];
        if id == b"APIC" {
            if let Some(image) = parse_apic_frame(body) {
                return Some(image);
            }
        } else if id == b"PIC" && version == 2 {
            // v2.2 PIC: encoding, 3-char image format, type, description, data.
            if body.len() > 5 {
                let encoding = body[0];
                let rest = &body[5..];
                if let Some(data) = data_after_description(rest, encoding) {
                    return Some(data.to_vec());
                }
            }
        }
        pos = body_end;
    }
    None
}

fn parse_apic_frame(body: &[u8]) -> Option<Vec<u8>> {
    if body.len() < 4 {
        return None;
    }
    let encoding = body[0];
    let mime_end = body[1..].iter().position(|&b| b == 0)? + 1;
    let after_mime = mime_end + 1; // index right after the NUL terminator
    if body.len() <= after_mime {
        return None;
    }
    // Picture type byte, then NUL-terminated description.
    let rest = &body[after_mime + 1..];
    data_after_description(rest, encoding).map(<[u8]>::to_vec)
}

/// Skips a NUL-terminated ID3 description (two bytes per char for UTF-16).
fn data_after_description(rest: &[u8], encoding: u8) -> Option<&[u8]> {
    if encoding == 1 || encoding == 2 {
        let mut i = 0;
        while i + 1 < rest.len() {
            if rest[i] == 0 && rest[i + 1] == 0 {
                let start = i + 2;
                return (start < rest.len()).then(|| &rest[start..]);
            }
            i += 2;
        }
        // Some taggers use single-byte terminators even for UTF-16.
        let start = rest.iter().position(|&b| b == 0)? + 1;
        (start < rest.len()).then(|| &rest[start..])
    } else {
        let start = rest.iter().position(|&b| b == 0)? + 1;
        (start < rest.len()).then(|| &rest[start..])
    }
}

/// Finds an ID3v2 tag inside a WAV RIFF chunk (`id3 ` / `ID3 `).
fn extract_wav_id3(data: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 12usize;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(data.len());
        if (id == b"id3 " || id == b"ID3 ") && body_end > body_start {
            if let Some(image) = extract_id3v2(&data[body_start..body_end]) {
                return Some(image);
            }
        }
        pos = body_start.saturating_add(size).saturating_add(size & 1);
    }
    None
}

/// First PICTURE block (type 6) from a FLAC stream.
fn extract_flac_picture(data: &[u8]) -> Option<Vec<u8>> {
    if !data.starts_with(b"fLaC") {
        return None;
    }
    let mut pos = 4usize;
    while pos + 4 <= data.len() {
        let last = data[pos] & 0x80 != 0;
        let block_type = data[pos] & 0x7f;
        let len = (usize::from(data[pos + 1]) << 16)
            | (usize::from(data[pos + 2]) << 8)
            | usize::from(data[pos + 3]);
        let body_start = pos + 4;
        let body_end = body_start.checked_add(len)?;
        if body_end > data.len() {
            return None;
        }
        if block_type == 6 {
            if let Some((_, picture)) = parse_flac_picture_block(&data[body_start..body_end]) {
                return Some(picture.to_vec());
            }
        }
        if last {
            break;
        }
        pos = body_end;
    }
    None
}

/// Parses the shared FLAC/Vorbis picture block structure (type + mime + image).
fn parse_flac_picture_block(block: &[u8]) -> Option<(String, &[u8])> {
    let be32 = |at: usize| -> Option<usize> {
        let bytes: [u8; 4] = block.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes) as usize)
    };
    let _picture_type = be32(0)?;
    let mime_len = be32(4)?;
    let mime_start = 8usize;
    let mime_end = mime_start.checked_add(mime_len)?;
    let mime = String::from_utf8_lossy(block.get(mime_start..mime_end)?).into_owned();
    let desc_len = be32(mime_end)?;
    let desc_end = mime_end.checked_add(4)?.checked_add(desc_len)?;
    // width, height, depth, colors
    let data_len_pos = desc_end.checked_add(16)?;
    let data_len = be32(data_len_pos)?;
    let data_start = data_len_pos.checked_add(4)?;
    let data_end = data_start.checked_add(data_len)?;
    let picture = block.get(data_start..data_end)?;
    if picture.is_empty() {
        return None;
    }
    Some((mime, picture))
}

/// Finds a Vorbis comment picture (`METADATA_BLOCK_PICTURE` or legacy
/// `COVERART`) inside an Ogg stream.
fn extract_vorbis_picture(data: &[u8]) -> Option<Vec<u8>> {
    for marker in [
        b"METADATA_BLOCK_PICTURE=".as_slice(),
        b"COVERART=".as_slice(),
    ] {
        let mut search_from = 0usize;
        while let Some(found) = find_bytes(&data[search_from..], marker) {
            let start = search_from + found + marker.len();
            let mut end = start;
            while end < data.len() && is_base64_byte(data[end]) {
                end += 1;
            }
            if end > start {
                if let Some(decoded) = base64_decode(&data[start..end]) {
                    if marker.starts_with(b"METADATA") {
                        if let Some((_, picture)) = parse_flac_picture_block(&decoded) {
                            return Some(picture.to_vec());
                        }
                    } else if !decoded.is_empty() {
                        return Some(decoded);
                    }
                }
            }
            search_from = start;
        }
    }
    None
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn is_base64_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'='
}

fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    fn value(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for &b in input {
        if b == b'=' {
            break;
        }
        let v = u32::from(value(b)?);
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// Walks ISO BMFF atoms looking for `covr` -> `data` artwork.
fn mp4_find_cover(data: &[u8], start: usize, end: usize, depth: usize) -> Option<Vec<u8>> {
    if depth > 8 || start >= end || end > data.len() {
        return None;
    }
    let mut pos = start;
    while pos + 8 <= end {
        let size32 = u32::from_be_bytes(data[pos..pos + 4].try_into().ok()?) as u64;
        let kind = &data[pos + 4..pos + 8];
        let (size, header) = if size32 == 1 {
            if pos + 16 > end {
                break;
            }
            let large = u64::from_be_bytes(data[pos + 8..pos + 16].try_into().ok()?);
            (large, 16usize)
        } else if size32 == 0 {
            ((end - pos) as u64, 8usize)
        } else {
            (size32, 8usize)
        };
        if size < header as u64 {
            break;
        }
        let atom_end = pos.saturating_add(size as usize).min(end);
        let body = pos + header;
        if kind == b"covr" {
            // Children of covr are `data` atoms: 8-byte header + type(4) + locale(4).
            let mut inner = body;
            while inner + 8 <= atom_end {
                let inner_size =
                    u32::from_be_bytes(data[inner..inner + 4].try_into().ok()?) as usize;
                let inner_kind = &data[inner + 4..inner + 8];
                if inner_size < 8 {
                    break;
                }
                let inner_end = inner.saturating_add(inner_size).min(atom_end);
                if inner_kind == b"data" && inner + 16 <= inner_end {
                    let picture = &data[inner + 16..inner_end];
                    if !picture.is_empty() {
                        return Some(picture.to_vec());
                    }
                }
                inner = inner_end;
            }
        } else if matches!(
            kind,
            b"moov" | b"udta" | b"meta" | b"ilst" | b"trak" | b"mdia"
        ) {
            // `meta` is a full box: skip its 4-byte version/flags.
            let child_start = if kind == b"meta" { body + 4 } else { body };
            if let Some(picture) = mp4_find_cover(data, child_start, atom_end, depth + 1) {
                return Some(picture);
            }
        }
        pos = atom_end;
    }
    None
}

/// Decodes an image to RGBA and downscales it to at most `max_size` on the
/// longer side. Returns `(size, rgba)`.
pub fn load_rgba_bounded(path: &Path, max_size: u32) -> Result<([usize; 2], Vec<u8>), String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Не удалось открыть изображение {}: {e}", path.display()))?;
    let image = image::load_from_memory(&bytes).map_err(|e| {
        format!(
            "Не удалось декодировать изображение {}: {e}",
            path.display()
        )
    })?;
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
                        self.texture =
                            Some(ctx.load_texture("track-cover", image, TextureOptions::LINEAR));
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

    fn test_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let image = image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 20, 30, 255]));
        image::DynamicImage::ImageRgba8(image)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    fn id3_with_apic(png: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.push(0); // ISO-8859-1
        body.extend_from_slice(b"image/png\0");
        body.push(3); // front cover
        body.push(0); // empty description
        body.extend_from_slice(png);
        let mut frame = Vec::new();
        frame.extend_from_slice(b"APIC");
        frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&body);
        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3\x03\x00\x00");
        let size = frame.len();
        tag.extend_from_slice(&[
            ((size >> 21) & 0x7F) as u8,
            ((size >> 14) & 0x7F) as u8,
            ((size >> 7) & 0x7F) as u8,
            (size & 0x7F) as u8,
        ]);
        tag.extend_from_slice(&frame);
        tag
    }

    fn flac_picture_block(png: &[u8]) -> Vec<u8> {
        let mut block = Vec::new();
        block.extend_from_slice(&3u32.to_be_bytes()); // front cover
        block.extend_from_slice(&9u32.to_be_bytes());
        block.extend_from_slice(b"image/png");
        block.extend_from_slice(&0u32.to_be_bytes()); // description
        block.extend_from_slice(&1u32.to_be_bytes());
        block.extend_from_slice(&1u32.to_be_bytes());
        block.extend_from_slice(&24u32.to_be_bytes());
        block.extend_from_slice(&0u32.to_be_bytes());
        block.extend_from_slice(&(png.len() as u32).to_be_bytes());
        block.extend_from_slice(png);
        block
    }

    #[test]
    fn extracts_embedded_art_from_supported_formats() {
        let png = test_png();
        // ID3v2 (mp3).
        assert_eq!(extract_id3v2(&id3_with_apic(&png)).unwrap(), png);
        // FLAC metadata block.
        let mut flac = b"fLaC".to_vec();
        let block = flac_picture_block(&png);
        flac.push(0x80 | 6);
        flac.extend_from_slice(&[
            ((block.len() >> 16) & 0xFF) as u8,
            ((block.len() >> 8) & 0xFF) as u8,
            (block.len() & 0xFF) as u8,
        ]);
        flac.extend_from_slice(&block);
        assert_eq!(extract_flac_picture(&flac).unwrap(), png);
        // Ogg Vorbis comment with base64 METADATA_BLOCK_PICTURE.
        let encoded = base64_encode(&block);
        let mut ogg = b"OggS".to_vec();
        ogg.extend_from_slice(b"\x03vorbis\x0bMETADATA_BLOCK_PICTURE=");
        ogg.extend_from_slice(encoded.as_bytes());
        ogg.push(0x01);
        assert_eq!(extract_vorbis_picture(&ogg).unwrap(), png);
        // MP4 covr -> data atom.
        let mut data_atom = Vec::new();
        data_atom.extend_from_slice(&((16 + png.len()) as u32).to_be_bytes());
        data_atom.extend_from_slice(b"data");
        data_atom.extend_from_slice(&13u32.to_be_bytes());
        data_atom.extend_from_slice(&0u32.to_be_bytes());
        data_atom.extend_from_slice(&png);
        let mut covr = Vec::new();
        covr.extend_from_slice(&((8 + data_atom.len()) as u32).to_be_bytes());
        covr.extend_from_slice(b"covr");
        covr.extend_from_slice(&data_atom);
        let mut ilst = Vec::new();
        ilst.extend_from_slice(&((8 + covr.len()) as u32).to_be_bytes());
        ilst.extend_from_slice(b"ilst");
        ilst.extend_from_slice(&covr);
        let mut meta = Vec::new();
        meta.extend_from_slice(&((12 + ilst.len()) as u32).to_be_bytes());
        meta.extend_from_slice(b"meta");
        meta.extend_from_slice(&[0, 0, 0, 0]);
        meta.extend_from_slice(&ilst);
        let mut udta = Vec::new();
        udta.extend_from_slice(&((8 + meta.len()) as u32).to_be_bytes());
        udta.extend_from_slice(b"udta");
        udta.extend_from_slice(&meta);
        let mut moov = Vec::new();
        moov.extend_from_slice(&((8 + udta.len()) as u32).to_be_bytes());
        moov.extend_from_slice(b"moov");
        moov.extend_from_slice(&udta);
        assert_eq!(mp4_find_cover(&moov, 0, moov.len(), 0).unwrap(), png);
    }

    fn base64_encode(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in input.chunks(3) {
            let b0 = u32::from(chunk[0]);
            let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
            let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    #[test]
    fn embedded_cover_extraction_and_cache_respect_manual_override() {
        let dir = std::env::temp_dir().join(format!("mp-embedded-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png = test_png();
        let track = dir.join("song.mp3");
        std::fs::write(&track, id3_with_apic(&png)).unwrap();
        let manual_cover = dir.join("cover.jpg");
        std::fs::write(&manual_cover, &png).unwrap();

        let cache_dir = dir.join("cache");
        let extracted = extract_embedded_cover_in(&track, &cache_dir).unwrap();
        assert_eq!(std::fs::read(&extracted).unwrap(), png);
        // Second call hits the cache and returns the same file.
        assert_eq!(
            extract_embedded_cover_in(&track, &cache_dir).unwrap(),
            extracted
        );

        let mut embedded = EmbeddedCoverCache::default();
        let map = HashMap::new();
        let resolved = resolve_track_cover_cached(&track, &map, &mut embedded).unwrap();
        assert_eq!(std::fs::read(&resolved).unwrap(), png);
        let manual = HashMap::from([(track.to_string_lossy().into_owned(), manual_cover.clone())]);
        assert_eq!(
            resolve_track_cover_cached(&track, &manual, &mut embedded),
            Some(manual_cover)
        );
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
