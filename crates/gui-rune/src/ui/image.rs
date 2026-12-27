//! Remote pictures: asked for while drawing, painted once they have arrived.
//!
//! Two caches: the host keeps the files on disk, and this keeps the few that
//! were drawn lately decoded. A decoded picture is a hundred times its file, so
//! it is made no larger than it is drawn and given up once off screen a while.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rune::{AppHandle, ImageCache, Pixels};
use tokio::sync::Semaphore;

use crate::backend::Backend;
use crate::state::State;

/// Decoded bytes kept for pictures no longer on screen.
const SPARE: usize = 6 << 20;
/// How long a picture that left the screen stays decoded.
const LINGER: Duration = Duration::from_secs(25);
/// Widths pictures are decoded at, in pixels of the screen.
const SIZES: [u16; 7] = [48, 96, 192, 384, 768, 1536, 3072];
/// Files fetched ahead at the same time.
const AHEAD: usize = 4;
/// Upper bound on remembered prefetch URLs so idle heap never grows unboundedly.
const MAX_AHEAD_REMEMBERED: usize = 512;
/// How long after a picture failed it is asked for again; every further failure makes the
/// wait four times as long. The host itself refuses to ask again within a minute.
const RETRY: Duration = Duration::from_secs(75);

enum Picture {
    Pending,
    Ready(rune::Image),
    Failed(Instant),
}

struct Slot {
    picture: Picture,
    /// The view that last asked for it, and when.
    drawn: u64,
    seen: Instant,
    /// How often in a row it failed.
    failures: u32,
}

impl Slot {
    fn new(view: u64, now: Instant) -> Self {
        Self { picture: Picture::Pending, drawn: view, seen: now, failures: 0 }
    }

    fn fail(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        self.picture = Picture::Failed(now);
    }

    fn failed(&self) -> bool {
        match &self.picture {
            Picture::Failed(_) => true,
            Picture::Ready(image) => image.is_ready() && image.error().is_some(),
            Picture::Pending => false,
        }
    }

    fn worth_another_try(&self, now: Instant) -> bool {
        let wait = RETRY * 4_u32.pow(self.failures.saturating_sub(1).min(5));
        matches!(self.picture, Picture::Failed(at) if now.duration_since(at) >= wait)
    }
}

#[derive(Default)]
struct Slots {
    /// Grouped by URL so lookups borrow `&str` with zero `String` allocations.
    by_url: HashMap<String, Vec<(u16, Slot)>>,
    /// Counts the views drawn.
    view: u64,
    /// Pixels of the screen to a point, zoom included.
    scale: f32,
    /// Timestamp captured once per frame in `begin_view` to avoid per-image `Instant::now()`.
    frame_now: Option<Instant>,
    /// Addresses already fetched ahead.
    ahead: HashSet<String>,
}

/// Every picture on screen, shared by clones of the state.
#[derive(Clone)]
pub struct Images {
    decoder: Option<Arc<ImageCache>>,
    slots: Arc<Mutex<Slots>>,
    ahead: Arc<Semaphore>,
    ready_rev: Arc<AtomicU64>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            decoder: None,
            slots: Arc::default(),
            ahead: Arc::new(Semaphore::new(AHEAD)),
            ready_rev: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl fmt::Debug for Images {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Images")
    }
}

impl Images {
    #[must_use]
    pub fn new(app: AppHandle<State>) -> Self {
        let ready_rev = Arc::new(AtomicU64::new(0));
        let rev = Arc::clone(&ready_rev);
        let wake = Arc::new(move || {
            rev.fetch_add(1, Ordering::Relaxed);
            app.update(|_s, _tx| {});
        });
        Self { decoder: Some(Arc::new(ImageCache::new(wake))), ready_rev, ..Self::default() }
    }

    /// Monotonic counter incremented whenever a decoded image becomes ready.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.ready_rev.load(Ordering::Relaxed)
    }

    /// Shared image decoder handle, so auxiliary loaders do not spin up a new cache.
    #[must_use]
    pub fn decoder(&self) -> Option<Arc<ImageCache>> {
        self.decoder.as_ref().map(Arc::clone)
    }

    fn slots(&self) -> MutexGuard<'_, Slots> {
        self.slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A new view is about to ask for its pictures, on a screen with `scale`
    /// pixels to a point.
    pub fn begin_view(&self, scale: f32) {
        let mut slots = self.slots();
        slots.view += 1;
        slots.scale = scale;
        slots.frame_now = Some(Instant::now());
    }

    /// The picture at `url` for an element about `points` across, or `None`
    /// while it loads, when it failed and when the app is offline: draw the
    /// placeholder then. The first ask starts the download.
    #[must_use]
    pub fn get(&self, backend: &Backend, url: &str, points: f32) -> Option<Pixels> {
        let decoder = self.decoder.as_ref()?;
        let tasks = backend.runtime_handle().filter(|_| !url.is_empty())?;
        let mut slots = self.slots();
        let size = size_for(points, slots.scale);
        let view = slots.view;
        let now = slots.frame_now.unwrap_or_else(Instant::now);
        if let Some(variants) = slots.by_url.get_mut(url) {
            if let Some((_, slot)) = variants.iter_mut().find(|(s, _)| *s == size) {
                slot.drawn = view;
                slot.seen = now;
                if slot.worth_another_try(now) {
                    slot.picture = Picture::Pending;
                    let meanwhile = other_size_in(variants);
                    drop(slots);
                    self.spawn_fetch(backend, decoder, url, size);
                    return meanwhile;
                }
                return match &slot.picture {
                    Picture::Ready(image) if image.is_ready() => {
                        image.error().is_none().then(|| image.pixels().clone())
                    }
                    Picture::Failed(_) => None,
                    _ => other_size_in(variants),
                };
            }
            variants.push((size, Slot::new(view, now)));
            let meanwhile = other_size_in(variants);
            drop(slots);
            self.spawn_fetch(backend, decoder, url, size);
            return meanwhile;
        }
        slots
            .by_url
            .insert(url.to_owned(), vec![(size, Slot::new(view, now))]);
        drop(slots);
        self.spawn_fetch(backend, decoder, url, size);
        let _ = tasks;
        None
    }

    /// Whether the picture at `url` was asked for and is not to be had, so that nothing need
    /// keep its place.
    #[must_use]
    pub fn failed(&self, url: &str) -> bool {
        self.slots().by_url.get(url).is_some_and(|variants| variants.iter().all(|(_, slot)| slot.failed()))
    }

    fn spawn_fetch(&self, backend: &Backend, decoder: &Arc<ImageCache>, url: &str, size: u16) {
        let (Some(host), Some(tasks)) = (backend.host().map(Arc::clone), backend.runtime_handle())
        else {
            return;
        };
        let (decoder, images, url) = (Arc::clone(decoder), self.clone(), url.to_owned());
        tasks.spawn(async move {
            let picture = match host.media().cached_image(&url).await {
                Ok(path) => tokio::fs::read(path).await.ok(),
                Err(error) => {
                    let error = error.to_string();
                    // A picture from there never shows until its host is let in.
                    if error.contains("invalid image host") {
                        tracing::warn!(%error, "picture refused");
                    } else {
                        tracing::debug!(%error, "picture not fetched");
                    }
                    None
                }
            };
            // Decoding wakes the window by itself; a failure has nothing to show.
            let picture = picture
                .map(|bytes| Picture::Ready(decoder.load_scaled(bytes, f32::from(size), 1.0)));
            let mut slots = images.slots();
            if let Some(variants) = slots.by_url.get_mut(&url) {
                if let Some((_, slot)) = variants.iter_mut().find(|(s, _)| *s == size) {
                    match picture {
                        Some(picture) => slot.picture = picture,
                        None => slot.fail(Instant::now()),
                    }
                }
            }
        });
    }

    /// Has the file at `url` on disk before anything draws it. Costs no memory.
    pub fn fetch_ahead(&self, backend: &Backend, url: &str) {
        let (Some(host), Some(tasks)) = (backend.host(), backend.runtime_handle()) else { return };
        if url.is_empty() {
            return;
        }
        {
            let mut slots = self.slots();
            if slots.ahead.len() >= MAX_AHEAD_REMEMBERED {
                slots.ahead.clear();
            }
            if !slots.ahead.insert(url.to_owned()) {
                return;
            }
        }
        let (host, gate, url) = (Arc::clone(host), Arc::clone(&self.ahead), url.to_owned());
        tasks.spawn(async move {
            let Ok(_turn) = gate.acquire().await else { return };
            if let Err(error) = host.media().cached_image(&url).await {
                tracing::debug!(%error, "picture not fetched ahead");
            }
        });
    }

    /// Gives up decoded pictures that have been off screen for a while, or all
    /// that are when the window is `hidden`. The disk still has them.
    pub fn tidy(&self, hidden: bool) {
        self.slots().tidy(hidden, Instant::now());
    }
}

/// The size to decode at for `points` on a screen of `scale` pixels to a point.
fn size_for(points: f32, scale: f32) -> u16 {
    let pixels = points * if scale > 0.0 { scale } else { 1.0 };
    // A picture drawn a hair larger than it is looks the same as one twice as big.
    SIZES.into_iter().find(|size| f32::from(*size) * 1.1 >= pixels).unwrap_or(SIZES[SIZES.len() - 1])
}

fn bytes(slot: &Slot) -> usize {
    match &slot.picture {
        Picture::Ready(image) => image
            .size()
            .map_or(0, |[w, h]| w as usize * h as usize * 4 * 4 / 3),
        _ => 0,
    }
}

/// The largest already-decoded size for a URL, to show until the requested size arrives.
fn other_size_in(variants: &[(u16, Slot)]) -> Option<Pixels> {
    variants
        .iter()
        .filter_map(|(size, slot)| match &slot.picture {
            Picture::Ready(image) if image.is_ready() && image.error().is_none() => {
                Some((*size, image.pixels()))
            }
            _ => None,
        })
        .max_by_key(|(size, _)| *size)
        .map(|(_, pixels)| pixels.clone())
}

impl Slots {
    fn tidy(&mut self, hidden: bool, now: Instant) {
        let view = self.view;
        let on_screen = |slot: &Slot| slot.drawn == view && !hidden;
        if hidden {
            self.by_url.clear();
            self.by_url.shrink_to(32);
            if self.ahead.len() > 128 {
                self.ahead.clear();
                self.ahead.shrink_to(0);
            }
            return;
        }
        self.by_url.retain(|_, variants| {
            variants.retain(|(_, slot)| on_screen(slot) || now.duration_since(slot.seen) < LINGER);
            !variants.is_empty()
        });
        let mut spare: Vec<(Instant, usize)> = self
            .by_url
            .values()
            .flatten()
            .filter(|(_, slot)| !on_screen(slot))
            .map(|(_, slot)| (slot.seen, bytes(slot)))
            .collect();
        spare.sort_unstable_by_key(|(seen, _)| std::cmp::Reverse(*seen));
        let mut kept = 0;
        let cut = spare.into_iter().find_map(|(seen, bytes)| {
            kept += bytes;
            (kept > SPARE).then_some(seen)
        });
        if let Some(cut) = cut {
            self.by_url.retain(|_, variants| {
                variants.retain(|(_, slot)| on_screen(slot) || slot.seen > cut);
                !variants.is_empty()
            });
        }
        if self.by_url.capacity() > self.by_url.len() * 4 + 64 {
            self.by_url.shrink_to(self.by_url.len().max(32));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_decoded_no_larger_than_they_are_drawn() {
        assert_eq!(size_for(24.0, 1.0), 48);
        assert_eq!(size_for(50.0, 1.0), 48);
        assert_eq!(size_for(64.0, 1.2), 96);
        assert_eq!(size_for(64.0, 2.0), 192);
        assert_eq!(size_for(9000.0, 2.0), 3072);
        assert_eq!(size_for(40.0, 0.0), 48);
    }

    #[test]
    fn a_picture_that_failed_is_asked_for_again_ever_more_rarely() {
        let start = Instant::now();
        let mut slot = Slot::new(1, start);
        assert!(!slot.worth_another_try(start + RETRY * 100));
        slot.fail(start);
        assert!(!slot.worth_another_try(start + RETRY / 2));
        assert!(slot.worth_another_try(start + RETRY));
        slot.fail(start);
        assert!(!slot.worth_another_try(start + RETRY * 3));
        assert!(slot.worth_another_try(start + RETRY * 4));
    }

    #[test]
    fn a_picture_is_gone_once_every_size_of_it_failed() {
        let (images, now) = (Images::default(), Instant::now());
        let sizes = vec![(48, Slot::new(1, now)), (96, Slot::new(1, now))];
        images.slots().by_url.insert("gone".to_owned(), sizes);
        let fail = |at: usize| {
            if let Some(sizes) = images.slots().by_url.get_mut("gone") {
                sizes[at].1.fail(now);
            }
        };
        fail(0);
        assert!(!images.failed("gone") && !images.failed("never asked for"));
        fail(1);
        assert!(images.failed("gone"));
    }

    #[test]
    fn only_what_left_the_screen_is_given_up() {
        let start = Instant::now();
        let mut slots = Slots { view: 2, ..Slots::default() };
        for (url, drawn) in [("shown", 2), ("gone", 1)] {
            let slot = Slot::new(drawn, start);
            slots.by_url.insert(url.to_owned(), vec![(48, slot)]);
        }
        slots.tidy(false, start + LINGER / 2);
        assert_eq!(slots.by_url.len(), 2);
        slots.tidy(false, start + LINGER * 2);
        assert!(slots.by_url.contains_key("shown") && slots.by_url.len() == 1);
        slots.tidy(true, start);
        assert!(slots.by_url.is_empty());
    }
}
