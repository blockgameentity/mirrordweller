//! CSS colour values, as community themes write them, to linear colours.

use rune::Color;

/// `value` as a colour, or `None` when it is not one this reader understands.
/// `var()` must already be substituted.
#[must_use]
pub fn parse(value: &str) -> Option<Color> {
    let value = value.trim().to_ascii_lowercase();
    match value.as_str() {
        "white" => return Some(srgb(1.0, 1.0, 1.0, 1.0)),
        "black" => return Some(srgb(0.0, 0.0, 0.0, 1.0)),
        "transparent" => return Some(srgb(0.0, 0.0, 0.0, 0.0)),
        _ => {}
    }
    if let Some(hex) = value.strip_prefix('#') {
        return parse_hex(hex);
    }
    if let Some(open) = value.find('(') {
        let name = &value[..open];
        let inner = value[open + 1..].strip_suffix(')')?;
        return match name {
            "rgb" | "rgba" => rgb_fn(inner),
            "hsl" | "hsla" => hsl_fn(inner),
            "oklch" => oklch_fn(inner),
            "oklab" => oklab_fn(inner),
            "color-mix" => color_mix(inner),
            _ => None,
        };
    }
    // The older shadcn form: a bare "222 47% 11%", meant for `hsl(var(--x))`.
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() >= 3 && parts[1].ends_with('%') && parts[2].ends_with('%') {
        return hsl_fn(&value);
    }
    None
}

fn srgb(r: f32, g: f32, b: f32, a: f32) -> Color {
    let decode = |v: f32| rune::color::srgb_decode(v.clamp(0.0, 1.0));
    Color { r: decode(r), g: decode(g), b: decode(b), a: a.clamp(0.0, 1.0) }
}

fn parse_hex(hex: &str) -> Option<Color> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let wide: String = match hex.len() {
        3 | 4 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => hex.to_owned(),
        _ => return None,
    };
    let channel = |at: usize| u8::from_str_radix(&wide[at..at + 2], 16).map(|v| f32::from(v) / 255.0);
    let alpha = if wide.len() == 8 { channel(6).ok()? } else { 1.0 };
    Some(srgb(channel(0).ok()?, channel(2).ok()?, channel(4).ok()?, alpha))
}

/// The channels of a function's arguments and the alpha after `/` (or a
/// fourth comma-separated value).
fn split_args(inner: &str) -> (Vec<&str>, Option<&str>) {
    let (body, slash) = match inner.split_once('/') {
        Some((body, alpha)) => (body, Some(alpha.trim())),
        None => (inner, None),
    };
    let mut parts: Vec<&str> =
        body.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
    let alpha = slash.or_else(|| (parts.len() == 4).then(|| parts[3]));
    parts.truncate(3);
    (parts, alpha)
}

/// A number, where `100%` means `full`.
fn number(text: &str, full: f32) -> Option<f32> {
    let text = text.trim();
    if text == "none" {
        return Some(0.0);
    }
    match text.strip_suffix('%') {
        Some(percent) => percent.parse::<f32>().ok().map(|v| v / 100.0 * full),
        None => text.parse().ok(),
    }
}

fn hue(text: &str) -> Option<f32> {
    let text = text.trim();
    if let Some(turn) = text.strip_suffix("turn") {
        return turn.parse::<f32>().ok().map(|v| v * 360.0);
    }
    number(text.strip_suffix("deg").unwrap_or(text), 360.0)
}

fn alpha_of(alpha: Option<&str>) -> Option<f32> {
    alpha.map_or(Some(1.0), |a| number(a, 1.0))
}

fn rgb_fn(inner: &str) -> Option<Color> {
    let (p, a) = split_args(inner);
    let channel = |i: usize| number(p.get(i)?, 255.0).map(|v| v / 255.0);
    Some(srgb(channel(0)?, channel(1)?, channel(2)?, alpha_of(a)?))
}

fn hsl_fn(inner: &str) -> Option<Color> {
    let (p, a) = split_args(inner);
    let h = hue(p.first()?)?.rem_euclid(360.0) / 30.0;
    let s = number(p.get(1)?.trim_end_matches('%'), 1.0)? / 100.0;
    let l = number(p.get(2)?.trim_end_matches('%'), 1.0)? / 100.0;
    let f = |n: f32| {
        let k = (n + h) % 12.0;
        l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Some(srgb(f(0.0), f(8.0), f(4.0), alpha_of(a)?))
}

fn oklch_fn(inner: &str) -> Option<Color> {
    let (p, a) = split_args(inner);
    let l = number(p.first()?, 1.0)?;
    let c = number(p.get(1)?, 0.4)?;
    let h = hue(p.get(2)?)?.to_radians();
    Some(from_oklab(l, c * h.cos(), c * h.sin(), alpha_of(a)?))
}

fn oklab_fn(inner: &str) -> Option<Color> {
    let (p, a) = split_args(inner);
    let l = number(p.first()?, 1.0)?;
    let x = number(p.get(1)?, 0.4)?;
    let y = number(p.get(2)?, 0.4)?;
    Some(from_oklab(l, x, y, alpha_of(a)?))
}

fn from_oklab(l: f32, a: f32, b: f32, alpha: f32) -> Color {
    let cube = |v: f32| v * v * v;
    let l_ = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let m = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let s = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    Color {
        r: (4.076_741_7 * l_ - 3.307_711_6 * m + 0.230_969_94 * s).clamp(0.0, 1.0),
        g: (-1.268_438 * l_ + 2.609_757_4 * m - 0.341_319_4 * s).clamp(0.0, 1.0),
        b: (-0.004_196_086 * l_ - 0.703_418_6 * m + 1.707_614_7 * s).clamp(0.0, 1.0),
        a: alpha.clamp(0.0, 1.0),
    }
}

/// Splits on commas that are not inside parentheses.
pub(super) fn split_top(text: &str, separator: char) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0_i32, 0, Vec::new());
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == separator && depth == 0 => {
                out.push(&text[from..at]);
                from = at + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&text[from..]);
    out
}

/// `color-mix(in <space>, a p%, b q%)`, mixed in linear light.
fn color_mix(inner: &str) -> Option<Color> {
    let parts = split_top(inner, ',');
    let [_, first, second] = parts.as_slice() else { return None };
    let side = |text: &str| -> Option<(Color, Option<f32>)> {
        let text = text.trim();
        match text.rsplit_once(' ') {
            Some((color, p)) if p.ends_with('%') && !color.is_empty() => {
                Some((parse(color)?, Some(number(p, 1.0)?)))
            }
            _ => Some((parse(text)?, None)),
        }
    };
    let (a, p) = side(first)?;
    let (b, q) = side(second)?;
    let p = p.unwrap_or_else(|| q.map_or(0.5, |q| 1.0 - q));
    let q = q.unwrap_or(1.0 - p);
    let sum = p + q;
    if sum <= 0.0 {
        return None;
    }
    let (p, q) = (p / sum, q / sum);
    // Weighted by alpha, so mixing with `transparent` only fades.
    let alpha = a.a * p + b.a * q;
    let channel = |x: f32, y: f32| {
        if alpha > 0.0 { (x * a.a * p + y * b.a * q) / alpha } else { 0.0 }
    };
    Some(Color {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: alpha * sum.min(1.0),
    })
}
