//! Trust rank and name colours as they are drawn, so they read in both themes.

use rune::Color;
use rune_kit::Kit;

use super::kit::rgb;

/// What text needs against its background.
const CONTRAST: f32 = 4.5;
/// Over the mark, so that rounding to 8 bits stays past it.
const MARGIN: f32 = 0.05;

/// The WCAG contrast of two opaque colours.
#[must_use]
pub fn ratio(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance(), b.luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, moved toward white or black until it has `least` contrast on `on`.
#[must_use]
pub fn readable(color: Color, on: Color, least: f32) -> Color {
    if ratio(color, on) >= least {
        return color;
    }
    let end = if ratio(Color::WHITE, on) >= ratio(Color::BLACK, on) { Color::WHITE } else { Color::BLACK };
    let at = |t: f32| Color {
        r: color.r + (end.r - color.r) * t,
        g: color.g + (end.g - color.g) * t,
        b: color.b + (end.b - color.b) * t,
        a: color.a,
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..16 {
        let mid = (low + high) / 2.0;
        if ratio(at(mid), on) >= least { high = mid } else { low = mid }
    }
    at(high)
}

/// [`readable`] on every one of `surfaces`.
#[must_use]
pub fn readable_on(color: Color, surfaces: &[Color], least: f32) -> Color {
    surfaces.iter().fold(color, |color, on| readable(color, *on, least))
}

/// A name or rank colour as it is drawn, with its hue kept. The light theme
/// darkens it until it reads on the darkest surface names sit on; the dark theme
/// lightens it until it reads on the lightest. A colour that already reads is
/// untouched, and the same goes for colours the user picked.
#[must_use]
pub fn on_page(color: Color, kit: &Kit) -> Color {
    let now = color.luminance();
    if kit.dark {
        let surface = [kit.c.bg_deep, kit.c.page, kit.c.layer_01]
            .into_iter()
            .map(Color::luminance)
            .fold(0.0, f32::max);
        let least = (surface + 0.05) * (CONTRAST + MARGIN) - 0.05;
        if now >= least {
            return color;
        }
        // Mixing with white in linear light raises luminance by the same share.
        let share = ((least - now) / (1.0 - now)).clamp(0.0, 1.0);
        let lift = |v: f32| v + (1.0 - v) * share;
        return Color { r: lift(color.r), g: lift(color.g), b: lift(color.b), a: color.a };
    }
    let surface = [kit.c.bg_deep, kit.c.page, kit.c.layer_01]
        .into_iter()
        .map(Color::luminance)
        .fold(1.0, f32::min);
    let most = ((surface + 0.05) / (CONTRAST + MARGIN) - 0.05).max(0.0);
    if now <= most {
        return color;
    }
    // Scaling linear light leaves hue and saturation alone.
    let scale = most / now;
    Color { r: color.r * scale, g: color.g * scale, b: color.b * scale, a: color.a }
}

/// [`on_page`] for a stored `#rrggbb`.
#[must_use]
pub fn hex_on_page(hex: &str, kit: &Kit) -> Option<Color> {
    u32::from_str_radix(hex.trim().trim_start_matches('#'), 16).ok().map(|v| on_page(rgb(v), kit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::State;
    use crate::trust::TRUST_COLORS;

    #[test]
    fn every_rank_colour_reads_in_both_themes() {
        let mut state = State::default();
        for dark in [false, true] {
            state.dark = dark;
            let kit = crate::ui::kit(&state);
            let picked = ["#FFFFFF", "#FFFF00", "#ABCDEF", "#000000", "#782F2F"];
            let ranks =
                TRUST_COLORS.iter().flat_map(|c| c.presets.iter().copied().chain([c.default]));
            for hex in ranks.chain(picked) {
                let shown = hex_on_page(hex, &kit).expect(hex);
                for surface in [kit.c.bg_deep, kit.c.page] {
                    let found = ratio(shown, surface);
                    assert!(found >= CONTRAST, "{hex} has {found}, dark: {dark}");
                }
            }
            // White needs no help in the dark.
            if dark {
                assert_eq!(hex_on_page("#FFFFFF", &kit), Some(rgb(0xFF_FFFF)));
            }
        }
    }
}
