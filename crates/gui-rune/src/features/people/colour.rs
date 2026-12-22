//! The per-person name colour, the same hex the web build derived from the id.

use rune::Color;

use crate::colour::colour_from_user_id;
use crate::ui::kit::rgb;

/// `getNameColour`.
pub fn name_colour(user_id: &str, dark: bool, style: &str) -> Color {
    rgb(name_rgb(colour_from_user_id(user_id), dark, style))
}

fn name_rgb(hash: u32, dark: bool, style: &str) -> u32 {
    let (start, span, light, chroma) = match (style, dark) {
        ("pastel", true) => (0.0, 360.0, 0.84, 0.09),
        ("pastel", false) => (0.0, 360.0, 0.56, 0.1),
        ("warm", true) => (345.0, 115.0, 0.78, 0.14),
        ("warm", false) => (345.0, 115.0, 0.55, 0.15),
        ("cool", true) => (180.0, 130.0, 0.76, 0.12),
        ("cool", false) => (180.0, 130.0, 0.52, 0.13),
        _ => {
            let hue = f64::from(hash) / 65535.0;
            return if dark { hsv(hue, 0.6, 1.0) } else { hsv(hue, 1.0, 0.7) };
        }
    };
    let hue = (start + f64::from(hash) / 65536.0 * span) % 360.0;
    oklch(light, chroma, hue)
}

fn hsv(h: f64, s: f64, v: f64) -> u32 {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    let (r, g, b) = match i as i64 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    pack([r, g, b].map(|c| (c * 255.0).round() as u32))
}

fn pack([r, g, b]: [u32; 3]) -> u32 {
    (r << 16) | (g << 8) | b
}

fn linear(lightness: f64, chroma: f64, hue: f64) -> [f64; 3] {
    let radians = hue.to_radians();
    let (a, b) = (chroma * radians.cos(), chroma * radians.sin());
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
    ]
}

fn oklch(lightness: f64, chroma: f64, hue: f64) -> u32 {
    let fits = |c: [f64; 3]| c.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v));
    let mut channels = linear(lightness, chroma, hue);
    if !fits(channels) {
        // Too vivid for the screen: give up chroma, keep hue and lightness.
        let (mut low, mut high) = (0.0, chroma);
        for _ in 0..16 {
            let mid = (low + high) / 2.0;
            if fits(linear(lightness, mid, hue)) {
                low = mid;
            } else {
                high = mid;
            }
        }
        channels = linear(lightness, low, hue);
    }
    pack(channels.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let srgb = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (srgb * 255.0).round() as u32
    }))
}
