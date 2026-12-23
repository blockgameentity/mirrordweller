//! Keeping the head's text readable over whatever someone picked as their
//! background: a translucent layer behind it, and brighter text on that layer.

use rune::{Color, El, col};
use rune_kit::Kit;

use super::model::text as field;
use crate::state::State;

/// What text needs against its background.
const WANTED: f32 = 4.5;

/// Whether a picture or gradient of theirs is behind the head.
pub(super) fn busy(s: &State) -> bool {
    let p = &s.features.profile;
    let set = |key: &str| !field(&p.user, key).is_empty();
    p.prefs.background
        && match field(&p.user, "backgroundType") {
            "gradient" => set("backgroundGradientTop") && set("backgroundGradientBottom"),
            "texture" => crate::profilebackgrounds::background_url(field(&p.user, "backgroundTextureId"))
                .is_some(),
            _ => false,
        }
}

/// WCAG contrast of two opaque colours.
pub(super) fn ratio(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance() + 0.05, b.luminance() + 0.05);
    a.max(b) / a.min(b)
}

fn srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn linear(c: f32) -> f32 {
    if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// `layer` at `alpha` over `under`, blended in linear light or in sRGB values;
/// renderers do either.
fn composite(layer: Color, under: Color, alpha: f32, in_srgb: bool) -> Color {
    let mix = |top: f32, bottom: f32| {
        if in_srgb {
            linear(srgb(top) * alpha + srgb(bottom) * (1.0 - alpha))
        } else {
            top * alpha + bottom * (1.0 - alpha)
        }
    };
    Color {
        r: mix(layer.r, under.r),
        g: mix(layer.g, under.g),
        b: mix(layer.b, under.b),
        a: 1.0,
    }
}

/// The lowest contrast `ink` can have on the layer, whatever is under it.
pub(super) fn worst(ink: Color, layer: Color, alpha: f32) -> f32 {
    [Color::WHITE, Color::BLACK]
        .into_iter()
        .flat_map(|under| [false, true].map(|space| composite(layer, under, alpha, space)))
        .map(|behind| ratio(ink, behind))
        .fold(f32::MAX, f32::min)
}

/// The thinnest layer that still gives `ink` its contrast.
pub(super) fn alpha_for(ink: Color, layer: Color) -> f32 {
    let mut alpha = 0.5;
    while alpha < 1.0 && worst(ink, layer, alpha) < WANTED {
        alpha += 0.01;
    }
    alpha.min(1.0)
}

/// The theme's layer: dark in the dark theme, light in the light one.
pub(super) fn layer(k: &Kit) -> Color {
    k.c.page.alpha(alpha_for(k.c.text_base, k.c.page))
}

/// The colour of secondary text in the head.
pub(super) fn ink(s: &State, k: &Kit) -> Color {
    if busy(s) { k.c.text_base } else { k.c.text_muted }
}

/// `color`, moved towards the text colour until it reads on the layer.
pub(super) fn readable(s: &State, k: &Kit, color: Color) -> Color {
    if !busy(s) {
        return color;
    }
    let alpha = alpha_for(k.c.text_base, k.c.page);
    (0..=10)
        .map(|step| color.mix(k.c.text_base, step as f32 / 10.0))
        .find(|mixed| worst(*mixed, k.c.page, alpha) >= WANTED)
        .unwrap_or(k.c.text_base)
}

/// `content` on the layer, when there is something behind to hide from.
pub(super) fn shield(s: &State, k: &Kit, content: El) -> El {
    if !busy(s) {
        return content;
    }
    col().w_full().padding(10.0).radius(10.0).fill(layer(k)).child(content)
}
