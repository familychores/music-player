//! Window background painting: theme default, solid, gradient, procedural
//! blur and user images (PNG/JPEG via the `image` crate).

use std::path::PathBuf;

use egui::{pos2, vec2, Color32, Context, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions};
use mp_theme::{Background, Rgba, Theme};

use crate::theme_ext::{c32, c32a};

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
            Self::Theme => "Как в теме",
            Self::Solid => "Сплошной цвет",
            Self::Gradient => "Градиент",
            Self::Blur => "Размытие (процедурное)",
            Self::Image => "Картинка",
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

/// Caches the uploaded background texture.
#[derive(Default)]
pub struct BackgroundRenderer {
    key: Option<ImageKey>,
    texture: Option<TextureHandle>,
    /// Last image loading error (shown in the themes tab).
    pub error: Option<String>,
}

impl BackgroundRenderer {
    /// Paints the background over `screen` (full window) into the background layer.
    pub fn paint(&mut self, ctx: &Context, screen: Rect, theme: &Theme, bg: &Background) {
        let painter = ctx.layer_painter(egui::LayerId::background());
        match bg {
            Background::ThemeDefault => paint_vertical_gradient(
                &painter,
                screen,
                c32(theme.window_bg),
                c32(theme.window_bg_alt),
            ),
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
                paint_blur_blobs(&painter, screen, *accent, *radius);
            }
            Background::Image { path, dim, blur } => {
                self.ensure_texture(ctx, path, *dim, *blur);
                if let Some(texture) = &self.texture {
                    let uv = cover_uv(screen.size(), texture.size_vec2());
                    painter.image(texture.id(), screen, uv, Color32::WHITE);
                    // A subtle theme-colored veil keeps UI text readable on bright photos.
                    painter.rect_filled(screen, 0.0, c32a(theme.window_bg, 0.22));
                } else {
                    paint_vertical_gradient(
                        &painter,
                        screen,
                        c32(theme.window_bg),
                        c32(theme.window_bg_alt),
                    );
                }
            }
        }
    }

    fn ensure_texture(&mut self, ctx: &Context, path: &PathBuf, dim: f32, blur: f32) {
        let key = ImageKey {
            path: path.clone(),
            dim_milli: (dim * 1000.0) as i32,
            blur_milli: (blur * 1000.0) as i32,
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.texture = None;
        self.error = None;
        if path.as_os_str().is_empty() {
            self.error = Some("Укажите путь к изображению (PNG или JPEG)".to_string());
            return;
        }
        match load_image(path, dim, blur) {
            Ok((size, rgba)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                self.texture = Some(ctx.load_texture("background-image", image, TextureOptions::LINEAR));
            }
            Err(error) => self.error = Some(error),
        }
    }
}

/// Loads an image, optionally blurs and dims it. Returns `(size, rgba)`.
fn load_image(path: &PathBuf, dim: f32, blur: f32) -> Result<([usize; 2], Vec<u8>), String> {
    use image::imageops::FilterType;

    let image = image::open(path)
        .map_err(|e| format!("Не удалось открыть изображение {}: {e}", path.display()))?;
    let mut rgba = image.to_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return Err("Пустое изображение".to_string());
    }
    const MAX_WIDTH: u32 = 1920;
    if rgba.width() > MAX_WIDTH {
        let new_h = (u64::from(rgba.height()) * u64::from(MAX_WIDTH) / u64::from(rgba.width())).max(1) as u32;
        rgba = image::imageops::resize(&rgba, MAX_WIDTH, new_h, FilterType::Triangle);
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

fn paint_blur_blobs(painter: &Painter, rect: Rect, accent: Rgba, radius: f32) {
    let radius = radius.clamp(40.0, 480.0);
    let (w, h) = (rect.width(), rect.height());
    let blobs = [
        (rect.left() + w * 0.22, rect.top() + h * 0.24, radius * 1.20, 0.40),
        (rect.left() + w * 0.80, rect.top() + h * 0.18, radius * 0.95, 0.32),
        (rect.left() + w * 0.64, rect.top() + h * 0.82, radius * 1.40, 0.34),
        (rect.left() + w * 0.10, rect.top() + h * 0.86, radius * 0.85, 0.26),
    ];
    const RINGS: usize = 26;
    for (cx, cy, blob_radius, strength) in blobs {
        for i in (0..RINGS).rev() {
            let f = (i + 1) as f32 / RINGS as f32;
            let ring_radius = blob_radius * f;
            let alpha = strength * (1.0 - f) * 0.42 + 0.012;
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
        assert_eq!(BgKind::of(&BgKind::Image.default_for(&theme)), BgKind::Image);
    }
}
