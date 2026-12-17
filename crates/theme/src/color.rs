//! RGBA color type with hex-string serde representation (`#RRGGBB` or `#RRGGBBAA`).

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

use crate::ThemeError;

/// Straight (non-premultiplied) 8-bit RGBA color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn opaque(self) -> Self {
        Self { a: 255, ..self }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub fn to_f32(self) -> [f32; 4] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            f32::from(self.a) / 255.0,
        ]
    }

    pub fn from_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self {
            r: c(r),
            g: c(g),
            b: c(b),
            a: c(a),
        }
    }

    /// Parses `#RGB`, `#RRGGBB` or `#RRGGBBAA` (the leading `#` is optional).
    pub fn from_hex(input: &str) -> Result<Self, ThemeError> {
        let s = input.trim().trim_start_matches('#');
        let hex = |part: &str| -> Result<u8, ThemeError> {
            u8::from_str_radix(part, 16).map_err(|_| ThemeError::Color(input.to_string()))
        };
        let chars: Vec<char> = s.chars().collect();
        let c = |i: usize| -> Result<char, ThemeError> {
            chars
                .get(i)
                .copied()
                .ok_or_else(|| ThemeError::Color(input.to_string()))
        };
        match s.len() {
            3 => {
                let dup = |ch: char| -> String {
                    let mut out = String::with_capacity(2);
                    out.push(ch);
                    out.push(ch);
                    out
                };
                Ok(Self::rgb(
                    hex(&dup(c(0)?))?,
                    hex(&dup(c(1)?))?,
                    hex(&dup(c(2)?))?,
                ))
            }
            6 => Ok(Self::rgb(hex(&s[0..2])?, hex(&s[2..4])?, hex(&s[4..6])?)),
            8 => Ok(Self::new(
                hex(&s[0..2])?,
                hex(&s[2..4])?,
                hex(&s[4..6])?,
                hex(&s[6..8])?,
            )),
            _ => Err(ThemeError::Color(input.to_string())),
        }
    }

    /// Formats as `#RRGGBB`, or `#RRGGBBAA` when not fully opaque.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }

    /// Linear interpolation in sRGB space, `t` clamped to `0.0..=1.0`.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8
        };
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl FromStr for Rgba {
    type Err = ThemeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_hex(s)
    }
}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Rgba::from_hex(&s).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let c = Rgba::new(0x12, 0x34, 0xAB, 0x80);
        assert_eq!(c.to_hex(), "#1234AB80");
        assert_eq!(Rgba::from_hex("#1234AB80").unwrap(), c);
        assert_eq!(Rgba::from_hex("1234ab80").unwrap(), c);
        assert_eq!(Rgba::from_hex("#fff").unwrap(), Rgba::rgb(255, 255, 255));
        assert_eq!(Rgba::rgb(255, 0, 16).to_hex(), "#FF0010");
        assert!(Rgba::from_hex("#12345").is_err());
        assert!(Rgba::from_hex("#zzzzzz").is_err());
        assert!(Rgba::from_hex("").is_err());
    }

    #[test]
    fn lerp_works() {
        let a = Rgba::rgb(0, 0, 0);
        let b = Rgba::rgb(100, 200, 40);
        assert_eq!(a.lerp(b, 0.5), Rgba::rgb(50, 100, 20));
        assert_eq!(a.lerp(b, -1.0), a);
        assert_eq!(a.lerp(b, 2.0), b);
    }
}
