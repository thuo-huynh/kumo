//! Derives the Accent shades from cover art.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Code, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Accent {
    pub base: String,
    pub on_accent: String,
    pub hover: String,
    pub pressed: String,
    pub muted: String,
    pub subtle: String,
    pub glow: String,
    pub tint06: String,
    pub tint12: String,
    pub tint25: String,
    pub buffered: String,
    pub header_wash: String,
}

#[derive(Clone, Copy)]
struct Hsl {
    h: f32,
    s: f32,
    l: f32,
}

fn to_hsl([r, g, b]: [f32; 3]) -> Hsl {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return Hsl { h: 0.0, s: 0.0, l };
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Hsl { h: h * 60.0, s, l }
}

fn to_rgb(Hsl { h, s, l }: Hsl) -> [u8; 3] {
    let channel = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        let a = s * l.min(1.0 - l);
        let v = l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round() as u8
    };
    [channel(0.0), channel(8.0), channel(4.0)]
}

fn hex(color: Hsl) -> String {
    let [r, g, b] = to_rgb(color);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn rgba(color: Hsl, alpha: f32) -> String {
    let [r, g, b] = to_rgb(color);
    format!("rgba({r}, {g}, {b}, {alpha})")
}

fn shift(color: Hsl, ds: f32, dl: f32) -> Hsl {
    Hsl {
        h: color.h,
        s: (color.s + ds).clamp(0.0, 1.0),
        l: (color.l + dl).clamp(0.0, 1.0),
    }
}

fn luminance(color: Hsl) -> f32 {
    let linear = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = to_rgb(color);
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// Quantises to 16 colours (two hue-preserving levels per channel would lose
/// too much, so the 16 most common 4-bit buckets are kept) and picks the one
/// with the highest saturation x population.
fn dominant(bytes: &[u8]) -> Result<Hsl> {
    let image = image::load_from_memory(bytes)
        .map_err(|e| AppError::new(Code::Parse, e.to_string()))?
        .thumbnail(96, 96)
        .to_rgba8();
    let mut buckets: HashMap<[u8; 3], (u32, [u32; 3])> = HashMap::new();
    for pixel in image.pixels().filter(|p| p[3] > 127) {
        let key = [pixel[0] >> 4, pixel[1] >> 4, pixel[2] >> 4];
        let entry = buckets.entry(key).or_default();
        entry.0 += 1;
        for i in 0..3 {
            entry.1[i] += pixel[i] as u32;
        }
    }
    let mut palette: Vec<_> = buckets.into_iter().collect();
    palette.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    palette
        .into_iter()
        .take(16)
        .map(|(_, (count, sum))| {
            let color = to_hsl(sum.map(|c| c as f32 / count as f32 / 255.0));
            (color.s * count as f32, color)
        })
        .reduce(|best, next| if next.0 > best.0 { next } else { best })
        .map(|(_, color)| color)
        .ok_or_else(|| AppError::new(Code::Parse, "Cover has no visible pixels"))
}

pub fn extract(bytes: &[u8], mode: Mode) -> Result<Accent> {
    let color = dominant(bytes)?;
    let (low, high) = match mode {
        Mode::Dark => (0.55, 0.80),
        Mode::Light => (0.30, 0.45),
    };
    let base = Hsl {
        h: color.h,
        s: color.s.min(0.55),
        l: color.l.clamp(low, high),
    };
    let on_accent = if luminance(base) > 0.35 {
        "#0b1020"
    } else {
        "#ffffff"
    };
    Ok(Accent {
        base: hex(base),
        on_accent: on_accent.into(),
        hover: hex(shift(base, 0.0, 0.06)),
        pressed: hex(shift(base, 0.0, -0.08)),
        muted: hex(shift(base, -0.25, -0.30)),
        subtle: hex(shift(base, -0.30, -0.38)),
        glow: rgba(base, 0.35),
        tint06: rgba(base, 0.06),
        tint12: rgba(base, 0.12),
        tint25: rgba(base, 0.25),
        buffered: rgba(base, 0.30),
        header_wash: rgba(base, 0.18),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    fn png(pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let image = RgbaImage::from_fn(32, 32, |x, y| Rgba(pixel(x, y)));
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn hsl_of(value: &str) -> Hsl {
        let part = |i| u8::from_str_radix(&value[i..i + 2], 16).unwrap() as f32 / 255.0;
        to_hsl([part(1), part(3), part(5)])
    }

    #[test]
    fn picks_the_saturated_colour_over_a_larger_grey_and_clamps_it() {
        let cover = png(|x, _| {
            if x < 8 {
                [230, 20, 20, 255]
            } else {
                [120, 120, 120, 255]
            }
        });
        for (mode, low, high) in [(Mode::Dark, 0.55, 0.80), (Mode::Light, 0.30, 0.45)] {
            let base = hsl_of(&extract(&cover, mode).unwrap().base);
            assert!(base.h < 5.0 || base.h > 355.0);
            assert!(base.s <= 0.56);
            assert!(base.l >= low - 0.01 && base.l <= high + 0.01);
        }
    }

    #[test]
    fn on_accent_contrasts_with_the_base() {
        let pale = png(|_, _| [250, 240, 120, 255]);
        assert_eq!(extract(&pale, Mode::Dark).unwrap().on_accent, "#0b1020");
        let deep = png(|_, _| [20, 20, 120, 255]);
        assert_eq!(extract(&deep, Mode::Light).unwrap().on_accent, "#ffffff");
    }

    #[test]
    fn empty_or_broken_covers_fail() {
        assert!(extract(b"not an image", Mode::Dark).is_err());
        assert!(extract(&png(|_, _| [0, 0, 0, 0]), Mode::Dark).is_err());
    }
}

/// Gives the coloured pixels of an icon the Accent's hue, keeping their own lightness.
/// Greys, such as the icon's background, stay as they are.
pub fn tint(rgba: &mut [u8], accent: [u8; 3]) {
    let target = to_hsl(accent.map(|c| c as f32 / 255.0));
    for pixel in rgba.chunks_exact_mut(4) {
        let color = to_hsl([pixel[0], pixel[1], pixel[2]].map(|c| c as f32 / 255.0));
        // The background is a very dark blue: saturated in HSL, but grey to the eye.
        if color.s < 0.25 || color.l < 0.2 {
            continue;
        }
        pixel[..3].copy_from_slice(&to_rgb(Hsl {
            h: target.h,
            s: target.s.min(color.s),
            l: color.l,
        }));
    }
}

/// Every pixel in this one colour, only its opacity kept.
pub fn flatten(rgba: &mut [u8], color: [u8; 3]) {
    for pixel in rgba.chunks_exact_mut(4) {
        pixel[..3].copy_from_slice(&color);
    }
}

/// `#rrggbb` as bytes.
pub fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let digits = value
        .strip_prefix('#')
        .filter(|d| d.len() == 6 && d.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[cfg(test)]
mod tint_tests {
    use super::*;

    #[test]
    fn tint_recolours_only_the_coloured_pixels() {
        let background = [11, 14, 18, 255];
        let mut pixels = [background, [80, 170, 240, 255]].concat();
        tint(&mut pixels, parse_hex("#ff4040").unwrap());
        assert_eq!(pixels[..4], background);
        assert!(
            pixels[4] > pixels[5] && pixels[4] > pixels[6],
            "now red: {pixels:?}"
        );
        assert_eq!(parse_hex("red"), None);
    }

    #[test]
    fn flatten_keeps_only_the_shape() {
        let mut pixels = [9, 8, 7, 0, 1, 2, 3, 128];
        flatten(&mut pixels, [255; 3]);
        assert_eq!(pixels, [255, 255, 255, 0, 255, 255, 255, 128]);
    }
}
