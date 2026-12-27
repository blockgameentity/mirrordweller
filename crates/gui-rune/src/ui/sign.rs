//! What lies under a group's sign. Many are drawn without a ground of their own: a white one
//! vanishes on a light page, a black one on a dark page.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{Color, El, Pixels, SurfaceFit};
use rune_kit::Kit;

const DARK: Color = Color { r: 0.012, g: 0.012, b: 0.016, a: 1.0 };
const LIGHT: Color = Color { r: 0.82, g: 0.82, b: 0.84, a: 1.0 };

/// Pictures judged before they are forgotten.
const KEPT: usize = 512;
/// About how many of a picture's pixels are looked at.
const SAMPLES: usize = 900;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    /// It has its own ground, or stands out on any.
    Any,
    Light,
    Dark,
}

/// How bright the part of `rgba` is that can be seen, where some of it cannot.
fn tone(rgba: &[u8]) -> Tone {
    let every = (rgba.len() / 4 / SAMPLES).max(1);
    let (mut count, mut seen, mut bright) = (0.0, 0.0, 0.0);
    for pixel in rgba.as_chunks::<4>().0.iter().step_by(every) {
        let alpha = f32::from(pixel[3]) / 255.0;
        let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(f32::from);
        count += 1.0;
        seen += alpha;
        bright += alpha * (0.299 * r + 0.587 * g + 0.114 * b);
    }
    // A round sign leaves a fifth of the square free and needs no help.
    if seen < 1.0 || seen / count > 0.75 {
        return Tone::Any;
    }
    match bright / seen {
        light if light > 160.0 => Tone::Light,
        dark if dark < 110.0 => Tone::Dark,
        _ => Tone::Any,
    }
}

fn tone_of(pixels: &Pixels) -> Tone {
    thread_local! {
        static KNOWN: RefCell<HashMap<(u64, u64), Tone>> = RefCell::default();
    }
    KNOWN.with_borrow_mut(|known| {
        if known.len() > KEPT {
            known.clear();
        }
        *known
            .entry(pixels.signature())
            .or_insert_with(|| pixels.to_rgba().map_or(Tone::Any, |(_, _, rgba)| tone(&rgba)))
    })
}

/// Fills `face` with a group's sign, on a ground that shows it.
#[must_use]
pub fn sign(k: &Kit, face: El, pixels: &Pixels) -> El {
    let page = k.c.surface_raised;
    let on_light = page.g > 0.4;
    let ground = match tone_of(pixels) {
        Tone::Light if on_light => DARK,
        Tone::Dark if !on_light => LIGHT,
        _ => page,
    };
    face.fill(ground).pixels_fit(pixels, SurfaceFit::Fill)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(pixel: [u8; 4], of: usize) -> Vec<u8> {
        (0..4096).flat_map(|at| if at % of == 0 { pixel } else { [0, 0, 0, 0] }).collect()
    }

    #[test]
    fn a_sign_without_a_ground_is_judged_by_what_can_be_seen_of_it() {
        assert_eq!(tone(&picture([255, 255, 255, 255], 3)), Tone::Light);
        assert_eq!(tone(&picture([10, 10, 20, 255], 3)), Tone::Dark);
        assert_eq!(tone(&picture([200, 90, 90, 255], 3)), Tone::Any);
    }

    #[test]
    fn a_picture_that_fills_its_square_keeps_the_page_as_its_ground() {
        assert_eq!(tone(&picture([255, 255, 255, 255], 1)), Tone::Any);
        assert_eq!(tone(&picture([0, 0, 0, 0], 1)), Tone::Any);
        assert_eq!(tone(&[]), Tone::Any);
    }
}
