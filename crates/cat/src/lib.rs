//! Procedural 16x16 pixel-art cat drawn with `egui::Painter::rect_filled`.
//!
//! No images: every frame is an ASCII sprite grid compiled into the binary
//! and painted cell by cell.
//!
//! Dance selection (see [`mood_for`]):
//! * no music / unknown BPM → [`Mood::Idle`] (sits, blinks)
//! * `BPM < 80` → [`Mood::Slow`] (gentle sway)
//! * `80 <= BPM < 140` → [`Mood::Caramelldansen`] (paws up, bouncing side to side)
//! * `BPM >= 140` → [`Mood::Fast`] (jumping)

use egui::{pos2, vec2, Color32, Painter, Rect};

/// Sprite grid size (16 × 16 pixels).
pub const GRID: usize = 16;

/// Cat mood derived from the music tempo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    Caramelldansen,
    Fast,
    Slow,
}

/// Chooses the dance for a tempo in beats per minute.
pub fn mood_for(bpm: Option<f32>) -> Mood {
    match bpm {
        None => Mood::Idle,
        Some(b) if !b.is_finite() || b <= 0.0 => Mood::Idle,
        Some(b) if b >= 140.0 => Mood::Fast,
        Some(b) if b >= 80.0 => Mood::Caramelldansen,
        Some(_) => Mood::Slow,
    }
}

/// Sprite grid type: 16 rows of 16 characters.
pub type Sprite = [&'static str; GRID];

const IDLE: Sprite = [
    "................",
    "...O......O.....",
    "..OAO....OAO....",
    "..OAAO..OAAO....",
    ".OAAAAO.OAAAAO..",
    ".OAAAAAAAAAAAAO.",
    ".OAAAAAAAAAAAAO.",
    ".OAAEEAAAAEEAAO.",
    ".OAPAAANNAAAPAO.",
    "..OAAAAAAAAAAO..",
    "...OAAAAAAAAO...",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAOO.",
    "..OAAWWWWWWAAOAO",
    "...OWWOOOOWWO.OO",
];

const BLINK: Sprite = [
    "................",
    "...O......O.....",
    "..OAO....OAO....",
    "..OAAO..OAAO....",
    ".OAAAAO.OAAAAO..",
    ".OAAAAAAAAAAAAO.",
    ".OAAAAAAAAAAAAO.",
    ".OAAOOAAAAOOAAO.",
    ".OAPAAANNAAAPAO.",
    "..OAAAAAAAAAAO..",
    "...OAAAAAAAAO...",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAOO.",
    "..OAAWWWWWWAAOAO",
    "...OWWOOOOWWO.OO",
];

const CARAMEL: Sprite = [
    "................",
    "...O......O.....",
    "..OAO....OAO....",
    "..OAAO..OAAO....",
    ".OAAAAO.OAAAAO..",
    ".OAAAAAAAAAAAAO.",
    ".OAAAAAAAAAAAAO.",
    "POOAAEEAAEEAAOOP",
    "OOAAAAPNNPAAAAOO",
    "..OAAAAAAAAAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OOWWOOOOOWWOO.",
];

const JUMP: Sprite = [
    "...O......O.....",
    "..OAO....OAO....",
    "..OAAO..OAAO....",
    ".OAAAAO.OAAAAO..",
    ".OAAAAAAAAAAAAO.",
    ".OAAEEAAAAEEAAO.",
    ".OAAAAPNNPAAAAO.",
    "..OAAAAAAAAAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    "..OAAWWWWWWAAO..",
    ".OOAAWWWWWWAAOO.",
    "OAAOOWWWWOOOAAO.",
    ".OO..OWWO..OO...",
    ".....OOOO.......",
];

/// Colors of the cat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub outline: Color32,
    pub fur: Color32,
    pub belly: Color32,
    pub pink: Color32,
    pub eye: Color32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            outline: Color32::from_rgb(0x3A, 0x2A, 0x22),
            fur: Color32::from_rgb(0xF5, 0xA7, 0x42),
            belly: Color32::from_rgb(0xFF, 0xF1, 0xDC),
            pink: Color32::from_rgb(0xFF, 0x8F, 0xA3),
            eye: Color32::from_rgb(0x2B, 0x1B, 0x12),
        }
    }
}

impl Palette {
    /// Maps one sprite character to a color (`None` = transparent).
    pub fn color(&self, ch: char) -> Option<Color32> {
        match ch {
            'O' => Some(self.outline),
            'A' => Some(self.fur),
            'W' => Some(self.belly),
            'P' | 'N' => Some(self.pink),
            'E' => Some(self.eye),
            _ => None,
        }
    }
}

/// One drawn frame: which sprite and where it is shifted (in grid cells).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    pub sprite: &'static Sprite,
    pub dx: i32,
    pub dy: i32,
}

/// Animation clock for the cat.
#[derive(Clone, Debug)]
pub struct CatAnimator {
    time: f32,
}

impl Default for CatAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl CatAnimator {
    pub fn new() -> Self {
        Self { time: 0.0 }
    }

    /// Advances the animation clock (seconds). Values are wrapped so precision
    /// stays high during long sessions.
    pub fn advance(&mut self, dt: f32) {
        self.time = (self.time + dt.clamp(0.0, 1.0)) % 3600.0;
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// Sets the clock directly (tests, seeking).
    pub fn set_time(&mut self, time: f32) {
        self.time = time.rem_euclid(3600.0);
    }

    /// How long until the next frame change, in seconds (for `request_repaint_after`).
    pub fn next_change_in(&self, mood: Mood) -> f32 {
        let (period, offset) = match mood {
            Mood::Idle => (3.2, 0.0),
            Mood::Caramelldansen => (0.34, 0.0),
            Mood::Fast => (0.13, 0.0),
            Mood::Slow => (0.8, 0.0),
        };
        let phase = (self.time + offset) % period;
        (period - phase).max(0.01)
    }

    /// The frame shown at the current time for `mood`.
    pub fn pose(&self, mood: Mood) -> Pose {
        let t = self.time;
        match mood {
            Mood::Idle => {
                // Blink briefly every 3.2 s.
                let phase = t.rem_euclid(3.2);
                let sprite = if phase >= 3.04 { &BLINK } else { &IDLE };
                Pose { sprite, dx: 0, dy: 0 }
            }
            Mood::Caramelldansen => {
                // Bounce left/right with paws up.
                let step = (t / 0.34).floor() as i64;
                if step.rem_euclid(2) == 0 {
                    Pose { sprite: &CARAMEL, dx: -1, dy: 0 }
                } else {
                    Pose { sprite: &CARAMEL, dx: 1, dy: -1 }
                }
            }
            Mood::Fast => {
                // Fast jumping.
                let step = (t / 0.13).floor() as i64;
                if step.rem_euclid(2) == 0 {
                    Pose { sprite: &JUMP, dx: 0, dy: -1 }
                } else {
                    Pose { sprite: &JUMP, dx: 0, dy: 1 }
                }
            }
            Mood::Slow => {
                // Gentle side-to-side sway.
                let step = (t / 0.8).floor() as i64;
                let dx = if step.rem_euclid(2) == 0 { -1 } else { 1 };
                Pose { sprite: &IDLE, dx, dy: 0 }
            }
        }
    }

    /// Paints the cat into `rect` (centered, aspect kept, clipped to `rect`).
    pub fn draw(&self, painter: &Painter, rect: Rect, mood: Mood) {
        self.draw_with_palette(painter, rect, mood, &Palette::default());
    }

    /// Same as [`draw`](Self::draw) with a custom palette.
    pub fn draw_with_palette(&self, painter: &Painter, rect: Rect, mood: Mood, palette: &Palette) {
        let pose = self.pose(mood);
        let cell = (rect.width().min(rect.height()) / GRID as f32).floor().max(1.0);
        let size = cell * GRID as f32;
        let origin = pos2(
            rect.center().x - size / 2.0 + pose.dx as f32 * cell,
            rect.center().y - size / 2.0 + pose.dy as f32 * cell,
        );
        let painter = painter.with_clip_rect(rect);
        for (y, row) in pose.sprite.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if let Some(color) = palette.color(ch) {
                    let min = origin + vec2(x as f32 * cell, y as f32 * cell);
                    painter.rect_filled(Rect::from_min_size(min, vec2(cell, cell)), 0.0, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_are_16x16_with_known_chars() {
        for (name, sprite) in [
            ("IDLE", &IDLE),
            ("BLINK", &BLINK),
            ("CARAMEL", &CARAMEL),
            ("JUMP", &JUMP),
        ] {
            assert_eq!(sprite.len(), GRID, "{name} row count");
            for (i, row) in sprite.iter().enumerate() {
                assert_eq!(row.chars().count(), GRID, "{name} row {i} width");
                for ch in row.chars() {
                    assert!(
                        matches!(ch, '.' | 'O' | 'A' | 'W' | 'P' | 'N' | 'E'),
                        "{name} row {i}: unknown char {ch:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn mood_thresholds() {
        assert_eq!(mood_for(None), Mood::Idle);
        assert_eq!(mood_for(Some(79.9)), Mood::Slow);
        assert_eq!(mood_for(Some(80.0)), Mood::Caramelldansen);
        assert_eq!(mood_for(Some(139.9)), Mood::Caramelldansen);
        assert_eq!(mood_for(Some(140.0)), Mood::Fast);
        assert_eq!(mood_for(Some(0.0)), Mood::Idle);
        assert_eq!(mood_for(Some(f32::NAN)), Mood::Idle);
    }

    #[test]
    fn animation_changes_over_time() {
        let mut cat = CatAnimator::new();
        assert_eq!(cat.pose(Mood::Idle).sprite, &IDLE);
        cat.set_time(0.2);
        assert_eq!(cat.pose(Mood::Idle).sprite, &IDLE);
        cat.set_time(3.1);
        assert_eq!(cat.pose(Mood::Idle).sprite, &BLINK);

        cat.set_time(0.1);
        let caramel_a = cat.pose(Mood::Caramelldansen);
        cat.set_time(0.4);
        let caramel_b = cat.pose(Mood::Caramelldansen);
        assert_ne!(caramel_a, caramel_b, "caramelldansen alternates frames");

        cat.set_time(0.05);
        let fast_a = cat.pose(Mood::Fast);
        cat.set_time(0.2);
        let fast_b = cat.pose(Mood::Fast);
        assert_ne!(fast_a, fast_b, "fast dance alternates frames");

        cat.set_time(0.05);
        let slow_a = cat.pose(Mood::Slow);
        cat.set_time(0.9);
        assert_ne!(slow_a, cat.pose(Mood::Slow), "slow sway alternates sides");

        cat.advance(0.5);
        assert!((cat.time() - 1.4).abs() < 1e-5);
        assert!(cat.next_change_in(Mood::Fast) > 0.0);
    }

    #[test]
    fn palette_maps_all_sprite_chars() {
        let p = Palette::default();
        assert!(p.color('.').is_none());
        for ch in ['O', 'A', 'W', 'P', 'N', 'E'] {
            assert!(p.color(ch).is_some(), "{ch}");
        }
    }
}
