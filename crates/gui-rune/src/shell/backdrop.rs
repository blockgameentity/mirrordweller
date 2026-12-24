//! The background picture behind the window, under a scrim of the page colour.

use std::fmt;
use std::sync::{Arc, Mutex};

use rune::{El, Image, ImageCache, SurfaceFit, el};
use rune_kit::Kit;

use super::slice;
use crate::state::State;

/// A path and what it decoded to.
type Slot = (String, Option<Image>);

/// The last local file asked for, decoded off the UI thread.
#[derive(Clone, Default)]
pub struct Decoded(Arc<Mutex<Option<Slot>>>);

impl fmt::Debug for Decoded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Decoded")
    }
}

/// The layer to put first under the page, when a picture is in use.
pub fn behind(s: &State, k: &Kit) -> Option<El> {
    let backdrop = crate::features::themes::backdrop(s)?;
    let pixels = if backdrop.local {
        local(s, &backdrop.source)
    } else {
        s.ui.images.get(&s.backend, &backdrop.source, 1600.0)
    }?;
    let cover = || el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    Some(
        cover()
            .key("backdrop")
            .child(cover().pixels_fit(&pixels, SurfaceFit::Fill))
            .child(cover().fill(k.c.page).opacity(f32::from(backdrop.scrim) / 100.0)),
    )
}

fn local(s: &State, path: &str) -> Option<rune::Pixels> {
    let cache = slice::read(s, |sh| sh.backdrop.clone());
    let mut slot = cache.0.lock().ok()?;
    if let Some((held, image)) = slot.as_ref() {
        if held == path {
            return image
                .as_ref()
                .filter(|image| image.is_ready() && image.error().is_none())
                .map(|image| image.pixels().clone());
        }
    }
    if !s.backend.is_online() {
        return None;
    }
    *slot = Some((path.to_owned(), None));
    drop(slot);
    let (path, store, shared_decoder) = (path.to_owned(), cache.clone(), s.ui.images.decoder());
    s.backend.blocking(
        "themes__background_backdrop",
        move |host| {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            let image = if let Some(decoder) = shared_decoder {
                decoder.load_scaled(bytes, 1920.0, 1.0)
            } else {
                let app = host.app().clone();
                let decoder = ImageCache::new(Arc::new(move || app.update(|_s, _tx| {})));
                decoder.load_scaled(bytes, 1920.0, 1.0)
            };
            if let Ok(mut slot) = store.0.lock() {
                if let Some(entry) = slot.as_mut().filter(|entry| entry.0 == path) {
                    entry.1 = Some(image);
                }
            }
            Ok::<_, String>(())
        },
        |_s, result, _tx| {
            if let Err(error) = result {
                tracing::warn!(%error, "background picture");
            }
        },
    );
    None
}

/// Drops the decoded local backdrop image so its pixel buffer is freed while hidden.
pub fn clear(s: &State) {
    let cache = slice::read(s, |sh| sh.backdrop.clone());
    if let Ok(mut slot) = cache.0.lock() {
        *slot = None;
    };
}

/// Puts a made-up picture in place of a local file, for the offline scenes.
pub fn insert(s: &State, path: &str, image: Image) {
    let cache = slice::read(s, |sh| sh.backdrop.clone());
    let Ok(mut slot) = cache.0.lock() else { return };
    *slot = Some((path.to_owned(), Some(image)));
}

/// White through bright colours to near black: the worst the scrim can meet.
pub fn harsh() -> Image {
    const STOPS: [[u8; 3]; 5] =
        [[255, 255, 255], [255, 236, 150], [120, 215, 255], [225, 80, 160], [8, 8, 12]];
    let (width, height) = (320_u32, 200_u32);
    let mut bytes = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = (x + y / 2) as f32 / (width + height / 2) as f32 * (STOPS.len() - 1) as f32;
            let stop = (at as usize).min(STOPS.len() - 2);
            let share = at - stop as f32;
            for channel in 0..3 {
                let (a, b) = (f32::from(STOPS[stop][channel]), f32::from(STOPS[stop + 1][channel]));
                bytes.push((a + (b - a) * share) as u8);
            }
            bytes.push(255);
        }
    }
    ImageCache::new(Arc::new(|| {})).rgba(width, height, bytes)
}
