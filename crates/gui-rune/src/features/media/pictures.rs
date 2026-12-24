//! Local pictures, read and decoded off the UI thread: thumbnails for grids and
//! whole images for the viewer. The newest request is served first, so a fast
//! scroll does not wait for rows long gone.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use rune::{Image, ImageCache};

use crate::backend::Backend;

const WORKERS: usize = 4;
const KEEP_THUMBS: usize = 500;
const KEEP_FULL: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    path: String,
    stamp: i64,
    full: bool,
}

#[derive(Clone)]
enum Slot {
    Pending,
    Ready(Image),
    Failed,
}

/// What to draw for a picture right now.
pub enum Look {
    Loading,
    Ready(Image),
    Failed,
}

#[derive(Default)]
struct Inner {
    decoder: Option<Arc<ImageCache>>,
    slots: HashMap<Key, (u64, Slot)>,
    queue: Vec<Key>,
    workers: usize,
    clock: u64,
}

impl Inner {
    fn trim(&mut self, full: bool) {
        let keep = if full { KEEP_FULL } else { KEEP_THUMBS };
        let mut ages: Vec<(u64, Key)> = self
            .slots
            .iter()
            .filter(|(key, _)| key.full == full)
            .map(|(key, (seen, _))| (*seen, key.clone()))
            .collect();
        if ages.len() < keep {
            return;
        }
        ages.sort_unstable_by_key(|(seen, _)| *seen);
        for (_, key) in ages.into_iter().take(keep / 4 + 1) {
            self.queue.retain(|queued| queued != &key);
            self.slots.remove(&key);
        }
    }
}

#[derive(Clone, Default)]
pub struct Pictures {
    inner: Arc<Mutex<Inner>>,
}

impl fmt::Debug for Pictures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pictures")
    }
}

impl Pictures {
    /// The small picture at `path`; `stamp` changes when the file does.
    pub fn thumb(&self, backend: &Backend, path: &str, stamp: i64) -> Look {
        self.get(backend, Key { path: path.to_owned(), stamp, full: false })
    }

    /// The whole picture, for the viewer.
    pub fn full(&self, backend: &Backend, path: &str, stamp: i64) -> Look {
        self.get(backend, Key { path: path.to_owned(), stamp, full: true })
    }

    fn get(&self, backend: &Backend, key: Key) -> Look {
        if key.path.is_empty() {
            return Look::Failed;
        }
        let Ok(mut inner) = self.inner.lock() else { return Look::Failed };
        inner.clock += 1;
        let now = inner.clock;
        if let Some((seen, slot)) = inner.slots.get_mut(&key) {
            *seen = now;
            return match slot {
                Slot::Ready(image) if image.error().is_some() => Look::Failed,
                Slot::Ready(image) if image.is_ready() => Look::Ready(image.clone()),
                Slot::Failed => Look::Failed,
                _ => Look::Loading,
            };
        }
        if !backend.is_online() {
            return Look::Loading;
        }
        inner.trim(key.full);
        inner.slots.insert(key.clone(), (now, Slot::Pending));
        inner.queue.push(key);
        let start = inner.workers < WORKERS;
        if start {
            inner.workers += 1;
        }
        drop(inner);
        if start {
            self.work(backend);
        }
        Look::Loading
    }

    fn work(&self, backend: &Backend) {
        let store = Arc::clone(&self.inner);
        backend.blocking(
            "app__ensure_screenshot_thumbnail",
            move |host| {
                loop {
                    let (key, decoder) = {
                        let Ok(mut inner) = store.lock() else { break };
                        let Some(key) = inner.queue.pop() else {
                            inner.workers -= 1;
                            break;
                        };
                        let decoder = Arc::clone(inner.decoder.get_or_insert_with(|| {
                            let app = host.app().clone();
                            Arc::new(ImageCache::new(Arc::new(move || app.update(|_s, _tx| {}))))
                        }));
                        (key, decoder)
                    };
                    let read = || -> Result<Vec<u8>, String> {
                        let screenshots = host.screenshots();
                        screenshots
                            .ensure_read_allowed(&key.path)
                            .map_err(|error| error.to_string())?;
                        let source = if key.full {
                            key.path.clone()
                        } else {
                            screenshots
                                .ensure_thumbnail(&key.path)
                                .map_err(|error| error.to_string())?
                        };
                        std::fs::read(source).map_err(|error| error.to_string())
                    };
                    let slot = match read() {
                        Ok(bytes) => Slot::Ready(decoder.load_scaled(
                            bytes,
                            if key.full { 1920.0 } else { 210.0 },
                            2.0,
                        )),
                        Err(error) => {
                            tracing::warn!(path = key.path, %error, "could not read a screenshot");
                            Slot::Failed
                        }
                    };
                    if let Ok(mut inner) = store.lock() {
                        if let Some(entry) = inner.slots.get_mut(&key) {
                            entry.1 = slot;
                        }
                    }
                    host.app().update(|_s, _tx| {});
                }
                Ok::<_, String>(())
            },
            |_s, _result, _tx| {},
        );
    }

    /// Puts a made-up picture in place of a file, for demo pages and tests.
    pub fn insert(&self, path: &str, stamp: i64, image: Image) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.clock += 1;
            let now = inner.clock;
            for full in [false, true] {
                let key = Key { path: path.to_owned(), stamp, full };
                inner.slots.insert(key, (now, Slot::Ready(image.clone())));
            }
        }
    }

    /// Drops decoded screenshots and pending thumbnail loads so memory returns when hidden or away.
    pub fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.slots.clear();
            inner.queue.clear();
            inner.decoder = None;
        }
    }
}

/// A sentence with `{count}` in it, whether the dictionary writes it as one
/// string or as `_one` and `_other`.
pub fn counted(base: &str, count: usize) -> String {
    if crate::i18n::lookup(base).is_some() {
        crate::i18n::display_with(base, &[("count", &count.to_string())])
    } else {
        crate::i18n::plural(base, count)
    }
}
