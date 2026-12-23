//! Pictures for the demo profile, painted here so no file has to ship.

use std::collections::HashMap;
use std::sync::Arc;

use rune::{Image, ImageCache};

pub(super) const FACE: &str = "demo:face";
pub(super) const BANNER: &str = "demo:banner";
pub(super) const PLATE: &str = "demo:nameplate";

fn paint(
    cache: &ImageCache,
    [width, height]: [u32; 2],
    colour: impl Fn(u32, u32) -> [u8; 4],
) -> Image {
    let bytes: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| colour(x, y))
        .collect();
    let image = cache.rgba(width, height, bytes);
    // A snapshot draws once, so the picture must be ready before it does.
    let _ = image.wait();
    image
}

/// A round head and shoulders.
fn face(x: u32, y: u32) -> [u8; 4] {
    let inside = |cx: i64, cy: i64, r: i64| {
        (i64::from(x) - cx).pow(2) + (i64::from(y) - cy).pow(2) <= r * r
    };
    if inside(64, 52, 24) || inside(64, 132, 48) {
        [250, 214, 190, 255]
    } else {
        [94, 70, 140, 255]
    }
}

/// Bright stripes: the busiest thing to put text near.
fn banner(x: u32, y: u32) -> [u8; 4] {
    match (x + y) / 24 % 4 {
        0 => [255, 255, 255, 255],
        1 => [255, 225, 77, 255],
        2 => [80, 220, 235, 255],
        _ => [240, 90, 160, 255],
    }
}

/// White and pink bands, partly clear, as a name plate is.
fn plate(x: u32, y: u32) -> [u8; 4] {
    let fade = (255 - x * 200 / 256) as u8;
    if ((x + 2 * y) / 16).is_multiple_of(2) {
        [255, 255, 255, fade]
    } else {
        [255, 120, 200, fade]
    }
}

pub(super) fn all() -> HashMap<String, Image> {
    let cache = ImageCache::new(Arc::new(|| {}));
    [
        (FACE, paint(&cache, [128, 128], face)),
        (BANNER, paint(&cache, [640, 200], banner)),
        (PLATE, paint(&cache, [256, 48], plate)),
    ]
    .into_iter()
    .map(|(url, image)| (url.to_owned(), image))
    .collect()
}
