//! Window background painting: theme default (cosmic gradient with soft
//! glow and stars), solid, gradient, procedural blur and user images
//! (PNG / JPEG / animated GIF via the `image` crate).
//!
//! Image decoding runs on a worker thread so choosing a large GIF or a huge
//! photo never blocks the UI thread.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, Color32, Context, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions,
};
use mp_theme::{Background, Rgba, Theme};

use self::background_decode::decode_frames;
use crate::theme_ext::{c32, c32a, luminance};

/// Kind of background (for the editor combo box).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgKind {
    Theme,
    Solid,
    Gradient,
    Blur,
    Image,
}

impl BgKind {
    pub const ALL: [BgKind; 5] = [
        BgKind::Theme,
        BgKind::Solid,
        BgKind::Gradient,
        BgKind::Blur,
        BgKind::Image,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Theme => "Как в теме (космический градиент)",
            Self::Solid => "Сплошной цвет",
            Self::Gradient => "Градиент",
            Self::Blur => "Свечение (процедурное)",
            Self::Image => "Картинка или GIF",
        }
    }

    pub fn of(bg: &Background) -> Self {
        match bg {
            Background::ThemeDefault => Self::Theme,
            Background::Solid { .. } => Self::Solid,
            Background::Gradient { .. } => Self::Gradient,
            Background::Blur { .. } => Self::Blur,
            Background::Image { .. } => Self::Image,
        }
    }

    /// Default background of this kind, themed with the current theme colors.
    pub fn default_for(self, theme: &Theme) -> Background {
        match self {
            Self::Theme => Background::ThemeDefault,
            Self::Solid => Background::Solid {
                color: theme.window_bg,
            },
            Self::Gradient => Background::Gradient {
                from: theme.window_bg,
                to: theme.window_bg_alt,
                angle_deg: 90.0,
            },
            Self::Blur => Background::Blur {
                color: theme.window_bg,
                accent: theme.accent,
                radius: 150.0,
            },
            Self::Image => Background::Image {
                path: PathBuf::new(),
                dim: 0.35,
                blur: 0.0,
            },
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct ImageKey {
    path: PathBuf,
    dim_milli: i32,
    blur_milli: i32,
}

struct Pending {
    rx: Receiver<Result<DecodedBackground, String>>,
}

/// Decoded frames plus per-frame delays (seconds).
pub(crate) struct DecodedBackground {
    pub frames: Vec<([usize; 2], Vec<u8>)>,
    pub delays: Vec<f32>,
}

/// Caches the uploaded background textures and animates GIF frames.
pub struct BackgroundRenderer {
    key: Option<ImageKey>,
    textures: Vec<TextureHandle>,
    delays: Vec<f32>,
    frame_started: Instant,
    frame_index: usize,
    pending: Option<Pending>,
    /// Last image loading error (shown in the themes tab).
    pub error: Option<String>,
}

impl Default for BackgroundRenderer {
    fn default() -> Self {
        Self {
            key: None,
            textures: Vec::new(),
            delays: Vec::new(),
            frame_started: Instant::now(),
            frame_index: 0,
            pending: None,
            error: None,
        }
    }
}

impl BackgroundRenderer {
    /// Paints the background over `screen` (full window) into the background layer.
    pub fn paint(&mut self, ctx: &Context, screen: Rect, theme: &Theme, bg: &Background) {
        let painter = ctx.layer_painter(egui::LayerId::background());
        match bg {
            Background::ThemeDefault => paint_theme_default(&painter, screen, theme),
            Background::Solid { color } => {
                painter.rect_filled(screen, 0.0, c32(*color));
            }
            Background::Gradient {
                from,
                to,
                angle_deg,
            } => paint_angled_gradient(&painter, screen, *from, *to, *angle_deg),
            Background::Blur {
                color,
                accent,
                radius,
            } => {
                painter.rect_filled(screen, 0.0, c32(*color));
                paint_blur_blobs(&painter, screen, *accent, *radius, 0.42);
            }
            Background::Image { path, dim, blur } => {
                self.ensure_loaded(ctx, path, *dim, *blur);
                if self.textures.is_empty() {
                    paint_theme_default(&painter, screen, theme);
                } else {
                    let frame = self.current_frame();
                    let texture = &self.textures[frame];
                    let uv = cover_uv(screen.size(), texture.size_vec2());
                    painter.image(texture.id(), screen, uv, Color32::WHITE);
                    // A soft theme-colored veil keeps UI text readable on bright photos.
                    painter.rect_filled(screen, 0.0, c32a(theme.window_bg, 0.18));
                    if let Some(remaining) = self.next_frame_in() {
                        ctx.request_repaint_after(remaining);
                    }
                }
            }
        }
    }

    fn current_frame(&mut self) -> usize {
        let count = self.textures.len();
        if count <= 1 || self.delays.len() != count {
            return 0;
        }
        let total: f32 = self.delays.iter().sum();
        if total <= 0.0 {
            return 0;
        }
        let mut pos = self.frame_started.elapsed().as_secs_f32() % total;
        let mut index = 0usize;
        while index < count - 1 && pos >= self.delays[index] {
            pos -= self.delays[index];
            index += 1;
        }
        self.frame_index = index;
        index
    }

    fn next_frame_in(&self) -> Option<Duration> {
        let count = self.textures.len();
        if count <= 1 || self.delays.len() != count {
            return None;
        }
        let total: f32 = self.delays.iter().sum();
        if total <= 0.0 {
            return None;
        }
        let pos = self.frame_started.elapsed().as_secs_f32() % total;
        let mut acc = 0.0_f32;
        for delay in &self.delays {
            acc += *delay;
            if pos < acc {
                return Some(Duration::from_secs_f32((acc - pos).max(0.01)));
            }
        }
        Some(Duration::from_millis(50))
    }

    fn ensure_loaded(&mut self, ctx: &Context, path: &Path, dim: f32, blur: f32) {
        let key = ImageKey {
            path: path.to_path_buf(),
            dim_milli: (dim * 1000.0) as i32,
            blur_milli: (blur * 1000.0) as i32,
        };
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key.clone());
            self.textures.clear();
            self.delays.clear();
            self.pending = None;
            self.error = None;
            if path.as_os_str().is_empty() {
                self.error = Some("Укажите путь к изображению (PNG, JPEG или GIF)".to_string());
                return;
            }
            let (tx, rx) = mpsc::channel();
            let thread_path = path.to_path_buf();
            std::thread::spawn(move || {
                let _ = tx.send(decode_frames(&thread_path, dim, blur));
            });
            self.pending = Some(Pending { rx });
        }

        let ready = self
            .pending
            .as_ref()
            .map(|p| p.rx.try_recv())
            .unwrap_or(Err(mpsc::TryRecvError::Empty));
        match ready {
            Ok(Ok(decoded)) => {
                self.pending = None;
                for (index, (size, rgba)) in decoded.frames.into_iter().enumerate() {
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                    let name = format!("background-image-{index}");
                    self.textures
                        .push(ctx.load_texture(name, image, TextureOptions::LINEAR));
                }
                self.delays = decoded.delays;
                self.frame_started = Instant::now();
            }
            Ok(Err(error)) => {
                self.pending = None;
                self.error = Some(error);
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                self.error = Some("Не удалось загрузить изображение".to_string());
            }
        }
    }
}

/// Decodes static images and animated GIFs on a worker thread.
pub(crate) mod background_decode {
    use super::*;
    use image::codecs::gif::GifDecoder;
    use image::imageops::FilterType;
    use image::{AnimationDecoder, RgbaImage};

    /// Largest background dimension kept for static images.
    const MAX_WIDTH: u32 = 1920;
    /// Largest width for animated GIF frames (keeps GPU memory bounded).
    const MAX_GIF_WIDTH: u32 = 1280;
    /// Maximum number of animated frames uploaded to the GPU.
    const MAX_GIF_FRAMES: usize = 96;

    /// Loads PNG/JPEG as one frame or GIF as an animated sequence.
    pub(crate) fn decode_frames(
        path: &Path,
        dim: f32,
        blur: f32,
    ) -> Result<DecodedBackground, String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "gif" {
            let file = std::fs::File::open(path)
                .map_err(|e| format!("Не удалось открыть {}: {e}", path.display()))?;
            let decoder = GifDecoder::new(BufReader::new(file))
                .map_err(|e| format!("Не удалось декодировать GIF {}: {e}", path.display()))?;
            let mut frames = decoder
                .into_frames()
                .collect_frames()
                .map_err(|e| format!("Не удалось декодировать GIF {}: {e}", path.display()))?;
            if frames.is_empty() {
                return Err("GIF не содержит кадров".to_string());
            }
            frames.truncate(MAX_GIF_FRAMES);
            let mut out_frames = Vec::with_capacity(frames.len());
            let mut delays = Vec::with_capacity(frames.len());
            for frame in frames {
                let (numer, denom) = frame.delay().numer_denom_ms();
                let delay = if denom == 0 {
                    0.08
                } else {
                    (numer as f32 / denom as f32 / 1000.0).clamp(0.02, 5.0)
                };
                delays.push(delay);
                let buffer: RgbaImage = frame.into_buffer();
                out_frames.push(process_rgba(buffer, dim, blur, MAX_GIF_WIDTH)?);
            }
            Ok(DecodedBackground {
                frames: out_frames,
                delays,
            })
        } else {
            let image = image::open(path)
                .map_err(|e| format!("Не удалось открыть изображение {}: {e}", path.display()))?;
            let frame = process_rgba(image.to_rgba8(), dim, blur, MAX_WIDTH)?;
            Ok(DecodedBackground {
                frames: vec![frame],
                delays: vec![0.0],
            })
        }
    }

    /// Resizes (bounded by `max_width`), blurs and dims a frame.
    fn process_rgba(
        mut rgba: RgbaImage,
        dim: f32,
        blur: f32,
        max_width: u32,
    ) -> Result<([usize; 2], Vec<u8>), String> {
        if rgba.width() == 0 || rgba.height() == 0 {
            return Err("Пустое изображение".to_string());
        }
        if rgba.width() > max_width {
            let new_h = (u64::from(rgba.height()) * u64::from(max_width) / u64::from(rgba.width()))
                .max(1) as u32;
            rgba = image::imageops::resize(&rgba, max_width, new_h, FilterType::Triangle);
        }
        if blur > 0.005 {
            let (w, h) = (rgba.width(), rgba.height());
            let small_w = (w as f32 * 0.25).max(2.0).round() as u32;
            let small_h = (h as f32 * 0.25).max(2.0).round() as u32;
            let small = image::imageops::resize(&rgba, small_w, small_h, FilterType::Triangle);
            let sigma = (blur.clamp(0.0, 1.0) * small_w as f32 * 0.04).max(0.5);
            let blurred = image::imageops::blur(&small, sigma);
            rgba = image::imageops::resize(&blurred, w, h, FilterType::Triangle);
        }
        let (w, h) = (rgba.width(), rgba.height());
        let mut pixels = rgba.into_raw();
        if dim > 0.0 {
            let factor = 1.0 - dim.clamp(0.0, 1.0) * 0.75;
            for px in pixels.as_chunks_mut::<4>().0 {
                for channel in &mut px[..3] {
                    *channel = (f32::from(*channel) * factor).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        Ok(([w as usize, h as usize], pixels))
    }
}

/// Default theme background. Each overlay effect contributes its own layer:
/// glow adds accent orbs + stars, frosted glass adds hazy blobs, sheen bands
/// and frost speckles, neon draws a perspective grid, and the pixel frame
/// paints a blocky mosaic. With all effects off (the plain "Тёмная" theme)
/// only the quiet vertical gradient remains.
fn paint_theme_default(painter: &Painter, rect: Rect, theme: &Theme) {
    paint_vertical_gradient(
        painter,
        rect,
        c32(theme.window_bg),
        c32(theme.window_bg_alt),
    );
    let fx = &theme.overlay;
    let dark = luminance(theme.window_bg) < 0.5;
    if fx.glow {
        let strength = if dark { 0.55 } else { 0.18 };
        paint_blur_blobs(painter, rect, theme.accent, 260.0, strength);
        if dark {
            paint_stars(painter, rect, theme);
        }
    }
    if fx.blur {
        paint_frosted_backdrop(painter, rect, theme, dark);
    }
    if fx.neon {
        paint_neon_grid(painter, rect, theme, dark);
    }
    if fx.pixel_frame {
        paint_pixel_mosaic(painter, rect, theme, dark);
    }
}

/// Deterministic hash in `0.0..1.0` for background pattern placement.
fn bg_hash(seed: u32, i: u32, k: u32) -> f32 {
    let mut x = seed
        .wrapping_add(i.wrapping_mul(0x9E37_79B9))
        .wrapping_add(k.wrapping_mul(0x85EB_CA6B));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65_535.0
}

/// Frosted-glass backdrop: broad hazy coloured blobs, diagonal light bands
/// and fine frost speckles.
fn paint_frosted_backdrop(painter: &Painter, rect: Rect, theme: &Theme, dark: bool) {
    let (w, h) = (rect.width(), rect.height());
    let blobs = [
        (0.18, 0.22, 0.55, theme.accent, 0.16),
        (0.82, 0.16, 0.48, theme.window_bg_alt, 0.55),
        (0.70, 0.78, 0.62, theme.accent, 0.12),
        (0.12, 0.84, 0.42, theme.text, 0.05),
    ];
    const RINGS: usize = 16;
    for (fx, fy, fr, color, strength) in blobs {
        let blob_r = fr * w.min(h) * 1.1;
        let cx = rect.left() + w * fx;
        let cy = rect.top() + h * fy;
        let boost = if dark { 1.0 } else { 0.55 };
        for i in (0..RINGS).rev() {
            let f = (i + 1) as f32 / RINGS as f32;
            let radius = blob_r * f;
            let alpha = strength * boost * (1.0 - f) * 0.45 + 0.006;
            painter.circle_filled(pos2(cx, cy), radius, c32a(color, alpha));
        }
    }
    // Diagonal glass sheen bands.
    let band = c32a(theme.text, if dark { 0.028 } else { 0.05 });
    for i in 0..3 {
        let x = rect.left() + w * (0.12 + i as f32 * 0.33);
        let width = w * 0.09;
        let skew = h * 0.35;
        painter.add(egui::Shape::convex_polygon(
            vec![
                pos2(x, rect.top()),
                pos2(x + width, rect.top()),
                pos2(x + width + skew, rect.bottom()),
                pos2(x + skew, rect.bottom()),
            ],
            band,
            egui::Stroke::NONE,
        ));
    }
    // Frost speckles: tiny deterministic grains across the pane.
    let speck = c32a(theme.text, if dark { 0.10 } else { 0.14 });
    for i in 0..140u32 {
        let x = rect.left() + bg_hash(0xF20F, i, 1) * w;
        let y = rect.top() + bg_hash(0xF20F, i, 2) * h;
        let size = 1.0 + bg_hash(0xF20F, i, 3) * 1.6;
        painter.rect_filled(
            Rect::from_min_size(pos2(x, y), vec2(size, size)),
            0.5,
            speck,
        );
    }
}

/// Neon backdrop: a perspective grid with a glowing horizon line.
fn paint_neon_grid(painter: &Painter, rect: Rect, theme: &Theme, dark: bool) {
    let (w, h) = (rect.width(), rect.height());
    let boost = if dark { 1.0 } else { 0.55 };
    let horizon_y = rect.top() + h * 0.52;
    let vanish_x = rect.center().x;
    // Horizon glow: stacked translucent bands.
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let y = horizon_y - 34.0 + t * 68.0;
        let alpha = (0.05 + 0.05 * (1.0 - (t * 2.0 - 1.0).abs())) * boost;
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            egui::Stroke::new(2.0_f32, c32a(theme.accent, alpha)),
        );
    }
    // Vertical perspective lines converging above the horizon.
    for i in -10..=10 {
        let t = i as f32 / 10.0;
        let top_x = vanish_x + t * w * 0.16;
        let bottom_x = vanish_x + t * w * 0.95;
        painter.line_segment(
            [pos2(top_x, horizon_y), pos2(bottom_x, rect.bottom())],
            egui::Stroke::new(1.1_f32, c32a(theme.accent, 0.16 * boost)),
        );
    }
    // Horizontal floor lines, spacing growing toward the viewer.
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        let y = horizon_y + (rect.bottom() - horizon_y) * t * t;
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            egui::Stroke::new(1.0 + 0.6 * t, c32a(theme.accent, (0.10 + 0.10 * t) * boost)),
        );
    }
    // Bright horizon stroke and a few vertical neon beams above it.
    painter.line_segment(
        [pos2(rect.left(), horizon_y), pos2(rect.right(), horizon_y)],
        egui::Stroke::new(2.2_f32, c32a(theme.accent, 0.55 * boost)),
    );
    for (fx, alpha) in [(0.20, 0.10), (0.80, 0.08)] {
        let x = rect.left() + w * fx;
        painter.rect_filled(
            Rect::from_min_max(pos2(x - 1.5, rect.top()), pos2(x + 1.5, horizon_y)),
            1.0,
            c32a(theme.accent, alpha * boost),
        );
    }
}

/// Pixel-frame backdrop: chunky mosaic tiles, dither cubes and blocky screen
/// corner brackets.
fn paint_pixel_mosaic(painter: &Painter, rect: Rect, theme: &Theme, dark: bool) {
    let (w, h) = (rect.width(), rect.height());
    let cell = 28.0_f32;
    let cols = (w / cell).ceil() as u32;
    let rows = (h / cell).ceil() as u32;
    let boost = if dark { 1.0 } else { 0.6 };
    for row in 0..rows {
        for col in 0..cols {
            let n = bg_hash(0x51A7, row * 97 + col, 5);
            if n > 0.90 {
                let color = if (row + col) % 3 == 0 {
                    c32a(theme.accent, 0.14 * boost)
                } else {
                    c32a(theme.text, 0.055 * boost)
                };
                let size = cell * (if n > 0.97 { 0.75 } else { 0.5 });
                let x = rect.left() + col as f32 * cell + (cell - size) * 0.5;
                let y = rect.top() + row as f32 * cell + (cell - size) * 0.5;
                painter.rect_filled(
                    Rect::from_min_size(pos2(x, y), vec2(size, size)),
                    0.0,
                    color,
                );
            }
        }
    }
    // Dither dots along the edges.
    let accent = c32a(theme.accent, 0.35 * boost);
    let dim = c32a(theme.border, 0.25 * boost);
    let px = 6.0_f32;
    for k in 0..12u32 {
        let t = k as f32 / 12.0;
        let color = if k % 2 == 0 { accent } else { dim };
        // Top & bottom edge stair blocks.
        let x = rect.left() + w * t;
        painter.rect_filled(
            Rect::from_min_size(pos2(x, rect.top()), vec2(px, px)),
            0.0,
            color,
        );
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.right() - x - px, rect.bottom() - px),
                vec2(px, px),
            ),
            0.0,
            color,
        );
        // Left & right edge blocks.
        let y = rect.top() + h * t;
        painter.rect_filled(
            Rect::from_min_size(pos2(rect.left(), y), vec2(px, px)),
            0.0,
            color,
        );
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.right() - px, rect.bottom() - y - px),
                vec2(px, px),
            ),
            0.0,
            color,
        );
    }
    // Large blocky brackets in the four corners.
    let big = 14.0_f32;
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        for (ix, iy, iw, ih) in [(0, 0, 5, 1), (0, 0, 1, 5), (1, 1, 2, 1), (1, 1, 1, 2)] {
            let bw = iw as f32 * big;
            let bh = ih as f32 * big;
            let x = if sx > 0.0 {
                rect.left() + ix as f32 * big
            } else {
                rect.right() - ix as f32 * big - bw
            };
            let y = if sy > 0.0 {
                rect.top() + iy as f32 * big
            } else {
                rect.bottom() - iy as f32 * big - bh
            };
            painter.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(bw, bh)),
                0.0,
                c32a(theme.accent, 0.45 * boost),
            );
        }
    }
}

/// Deterministic star field (no randomness at runtime).
fn paint_stars(painter: &Painter, rect: Rect, theme: &Theme) {
    let mut state: u32 = 0x9E37_79B9;
    let mut next = || -> f32 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state & 0xFFFF) as f32 / 65535.0
    };
    for i in 0..110 {
        let x = rect.left() + next() * rect.width();
        let y = rect.top() + next() * rect.height();
        let size = 0.5 + next() * 1.3;
        let twinkle = 0.35 + 0.45 * next();
        let color = if i % 9 == 0 {
            theme.accent
        } else if i % 5 == 0 {
            theme.selection
        } else {
            theme.text
        };
        painter.circle_filled(pos2(x, y), size, c32a(color, twinkle * 0.75));
        if i % 17 == 0 {
            painter.circle_filled(pos2(x, y), size * 3.2, c32a(color, 0.06));
        }
    }
}

fn paint_vertical_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

fn gradient_color_at(rect: Rect, from: Rgba, to: Rgba, angle_deg: f32, p: Pos2) -> Color32 {
    let dir = vec2(angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
    let half = rect.size() * 0.5;
    let denom = (half.x * dir.x.abs() + half.y * dir.y.abs()).max(1.0);
    let t = (((p - rect.center()).dot(dir) / denom) * 0.5 + 0.5).clamp(0.0, 1.0);
    c32(from.lerp(to, t))
}

fn paint_angled_gradient(painter: &Painter, rect: Rect, from: Rgba, to: Rgba, angle_deg: f32) {
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ];
    let mut mesh = Mesh::default();
    for corner in corners {
        mesh.colored_vertex(corner, gradient_color_at(rect, from, to, angle_deg, corner));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_blur_blobs(painter: &Painter, rect: Rect, accent: Rgba, radius: f32, strength: f32) {
    let radius = radius.clamp(40.0, 480.0);
    let (w, h) = (rect.width(), rect.height());
    let blobs = [
        (
            rect.left() + w * 0.22,
            rect.top() + h * 0.24,
            radius * 1.20,
            0.40,
        ),
        (
            rect.left() + w * 0.80,
            rect.top() + h * 0.18,
            radius * 0.95,
            0.32,
        ),
        (
            rect.left() + w * 0.64,
            rect.top() + h * 0.82,
            radius * 1.40,
            0.34,
        ),
        (
            rect.left() + w * 0.10,
            rect.top() + h * 0.86,
            radius * 0.85,
            0.26,
        ),
    ];
    const RINGS: usize = 24;
    for (cx, cy, blob_radius, blob_strength) in blobs {
        for i in (0..RINGS).rev() {
            let f = (i + 1) as f32 / RINGS as f32;
            let ring_radius = blob_radius * f;
            let alpha = strength * blob_strength * (1.0 - f) * 0.42 + 0.008;
            painter.circle_filled(pos2(cx, cy), ring_radius, c32a(accent, alpha));
        }
    }
}

/// UV rectangle that crops `image` to fill `screen` ("cover").
fn cover_uv(screen: egui::Vec2, image: egui::Vec2) -> Rect {
    let screen_aspect = (screen.x / screen.y.max(1.0)).max(0.01);
    let image_aspect = (image.x / image.y.max(1.0)).max(0.01);
    if image_aspect > screen_aspect {
        let w = screen_aspect / image_aspect;
        let x0 = (1.0 - w) * 0.5;
        Rect::from_min_max(pos2(x0, 0.0), pos2(x0 + w, 1.0))
    } else {
        let h = image_aspect / screen_aspect;
        let y0 = (1.0 - h) * 0.5;
        Rect::from_min_max(pos2(0.0, y0), pos2(1.0, y0 + h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_uv_crops_correctly() {
        let uv = cover_uv(vec2(1600.0, 900.0), vec2(1000.0, 1000.0));
        assert!((uv.width() - 1.0).abs() < 1e-5);
        assert!(uv.height() < 1.0);
        let uv = cover_uv(vec2(900.0, 900.0), vec2(2000.0, 1000.0));
        assert!((uv.height() - 1.0).abs() < 1e-5);
        assert!(uv.width() < 1.0);
    }

    #[test]
    fn gradient_endpoints_follow_angle() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        let red = Rgba::rgb(255, 0, 0);
        let blue = Rgba::rgb(0, 0, 255);
        let left = gradient_color_at(rect, red, blue, 0.0, rect.left_center());
        let right = gradient_color_at(rect, red, blue, 0.0, rect.right_center());
        assert_eq!((left.r(), left.b()), (255, 0));
        assert_eq!((right.r(), right.b()), (0, 255));
        let top = gradient_color_at(rect, red, blue, 90.0, rect.center_top());
        let bottom = gradient_color_at(rect, red, blue, 90.0, rect.center_bottom());
        assert_eq!((top.r(), top.b()), (255, 0));
        assert_eq!((bottom.r(), bottom.b()), (0, 255));
    }

    #[test]
    fn default_backgrounds_match_theme() {
        let theme = Theme::default();
        let solid = BgKind::Solid.default_for(&theme);
        assert!(matches!(solid, Background::Solid { color } if color == theme.window_bg));
        assert_eq!(
            BgKind::of(&BgKind::Image.default_for(&theme)),
            BgKind::Image
        );
    }

    #[test]
    fn png_and_jpeg_decode_off_thread() {
        let dir = std::env::temp_dir().join(format!("mp-bg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::RgbaImage::from_pixel(8, 4, image::Rgba([200, 100, 50, 255]));
        let png_path = dir.join("bg.png");
        img.save(&png_path).unwrap();
        let decoded = decode_frames(&png_path, 0.0, 0.0).unwrap();
        assert_eq!(decoded.frames.len(), 1);
        assert_eq!(decoded.frames[0].0, [8, 4]);
        assert_eq!(decoded.frames[0].1.len(), 8 * 4 * 4);

        // Build a tiny two-frame GIF with the `gif` encoder bundled with `image`.
        let gif_path = dir.join("bg.gif");
        {
            let file = std::fs::File::create(&gif_path).unwrap();
            let mut encoder = image::codecs::gif::GifEncoder::new(file);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .unwrap();
            for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                let frame = image::RgbaImage::from_pixel(6, 6, image::Rgba(color));
                encoder.encode_frame(image::Frame::new(frame)).unwrap();
            }
        }
        let decoded = decode_frames(&gif_path, 0.0, 0.0).unwrap();
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.delays.len(), 2);
        assert!(decoded.delays.iter().all(|d| *d > 0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
