//! Remote pictures: asked for while drawing, painted once they have arrived.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use rune::{AppHandle, ImageCache, Pixels};

use crate::backend::Backend;
use crate::state::State;

/// Pictures kept decoded before the least recently drawn are dropped.
const KEEP: usize = 800;

enum Slot {
    Pending,
    Ready(rune::Image),
    Failed,
}

#[derive(Default)]
struct Slots {
    by_key: HashMap<(String, u16), (u64, Slot)>,
    clock: u64,
}

/// Every picture on screen, shared by clones of the state.
#[derive(Clone, Default)]
pub struct Images {
    decoder: Option<Arc<ImageCache>>,
    slots: Arc<Mutex<Slots>>,
}

impl fmt::Debug for Images {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Images")
    }
}

impl Images {
    #[must_use]
    pub fn new(app: AppHandle<State>) -> Self {
        let wake = Arc::new(move || app.update(|_s, _tx| {}));
        Self { decoder: Some(Arc::new(ImageCache::new(wake))), slots: Arc::default() }
    }

    /// The picture at `url` for an element about `points` across, or `None`
    /// while it loads, when it failed and when the app is offline: draw the
    /// placeholder then. The first ask starts the download.
    #[must_use]
    pub fn get(&self, backend: &Backend, url: &str, points: f32) -> Option<Pixels> {
        let decoder = self.decoder.as_ref()?;
        if url.is_empty() || !backend.is_online() {
            return None;
        }
        let bucket: u16 = match points {
            p if p <= 48.0 => 48,
            p if p <= 200.0 => 200,
            p if p <= 512.0 => 512,
            _ => 2048,
        };
        let key = (url.to_owned(), bucket);
        let mut slots = self.slots.lock().ok()?;
        slots.clock += 1;
        let now = slots.clock;
        if let Some((seen, slot)) = slots.by_key.get_mut(&key) {
            *seen = now;
            return match slot {
                Slot::Ready(image) if image.is_ready() && image.error().is_none() => {
                    Some(image.pixels().clone())
                }
                _ => None,
            };
        }
        slots.make_room();
        slots.by_key.insert(key.clone(), (now, Slot::Pending));
        drop(slots);

        let (decoder, store) = (Arc::clone(decoder), Arc::clone(&self.slots));
        let url = url.to_owned();
        backend.call(
            "image",
            move |host| async move {
                let loaded = match host.media().cached_image(&url).await {
                    Ok(path) => tokio::fs::read(path).await.map_err(|error| error.to_string()),
                    Err(error) => Err(error.to_string()),
                };
                let slot = loaded.map_or(Slot::Failed, |bytes| {
                    Slot::Ready(decoder.load_scaled(bytes, f32::from(bucket), 2.0))
                });
                if let Ok(mut slots) = store.lock() {
                    if let Some(entry) = slots.by_key.get_mut(&key) {
                        entry.1 = slot;
                    }
                }
                Ok::<_, String>(())
            },
            |_s, _result, _tx| {},
        );
        None
    }
}

impl Slots {
    fn make_room(&mut self) {
        if self.by_key.len() < KEEP {
            return;
        }
        let mut ages: Vec<u64> = self.by_key.values().map(|(seen, _)| *seen).collect();
        ages.sort_unstable();
        let cutoff = ages[ages.len() / 4];
        self.by_key.retain(|_, (seen, _)| *seen > cutoff);
    }
}
