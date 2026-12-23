//! What the journey asks the host for: the recorded days, their visits a week
//! at a time, and the screenshots taken during them.

use std::collections::HashMap;
use std::sync::Arc;

use rune::ImageCache;
use vrcx_0_contracts::activity_page::{
    ActivityJourneyDayInput, ActivityJourneyDaysInput, ActivityJourneyVisit,
};
use vrcx_0_core::screenshots::{ScreenshotTimeWindow, ScreenshotWindowImages};
use vrcx_0_core::OwnerId;
use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;

use super::journey_model::{self, Range, PAGE_DAYS};
use super::load;
use super::model::utc_offset_minutes;
use crate::backend::Host;
use crate::state::State;

/// Thumbnails fetched for one visit.
const PHOTOS: i64 = 6;

/// One screenshot with its decoded thumbnail.
#[derive(Debug, Clone)]
pub struct Shot {
    pub path: String,
    pub name: String,
    pub image: Option<Arc<rune::Image>>,
    /// The picture at full size, read when it is shown large.
    pub full: Option<Arc<rune::Image>>,
}

#[derive(Debug, Clone, Default)]
pub struct Photos {
    pub total: i64,
    pub shots: Vec<Shot>,
}

/// The thumbnail decoder, made on first use.
#[derive(Clone)]
struct Decoder(Arc<ImageCache>);

impl std::fmt::Debug for Decoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Decoder")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Journey {
    /// The chosen dates, both inclusive.
    pub range: Range,
    /// Every day with something recorded.
    pub days: Vec<String>,
    /// The days of the range, newest first.
    pub listed: Vec<String>,
    pub days_loading: bool,
    pub loading: bool,
    /// How many of `listed` have been asked for.
    pub loaded: usize,
    pub visits: Arc<Vec<ActivityJourneyVisit>>,
    pub photos: HashMap<String, Photos>,
    pub error: String,
    generation: u64,
    cache: Option<Decoder>,
    /// A library scan is running; its end refreshes the pictures.
    scanning: bool,
    /// The screenshot shown large.
    pub preview: Option<Shot>,
}

impl Journey {
    pub fn busy(&self) -> bool {
        self.loading || self.days_loading
    }

    pub fn has_more(&self) -> bool {
        self.loaded < self.listed.len()
    }
}

/// The days again, then the first page.
pub fn reload(s: &mut State) {
    let owner = s.store.me().to_owned();
    if owner.is_empty() {
        return;
    }
    let journey = &mut s.features.activity.journey;
    journey.generation += 1;
    journey.days_loading = true;
    journey.loading = false;
    journey.error.clear();
    let generation = journey.generation;
    let input = ActivityJourneyDaysInput {
        owner_user_id: OwnerId::new(owner),
        utc_offset_minutes: utc_offset_minutes(),
    };
    s.backend.blocking(
        "activity_journey_days",
        move |host| host.local_data().activity_journey_days(input),
        move |s, result, _tx| {
            let journey = &mut s.features.activity.journey;
            if journey.generation != generation {
                return;
            }
            journey.days_loading = false;
            match result {
                Ok(days) => journey.days = days,
                Err(error) => {
                    journey.days.clear();
                    journey.error = error;
                }
            }
            first_page(s);
        },
    );
    scan(s);
}

/// The range changed: same days, pages from the start.
pub fn restart_pages(s: &mut State) {
    s.features.activity.journey.generation += 1;
    s.features.activity.journey.loading = false;
    s.features.activity.journey.error.clear();
    first_page(s);
}

fn first_page(s: &mut State) {
    let journey = &mut s.features.activity.journey;
    journey.listed = journey_model::days_in_range(&journey.days, journey.range);
    journey.loaded = 0;
    journey.visits = Arc::default();
    journey.photos.clear();
    load_more(s);
}

/// The next week of days, unless one is on its way.
pub fn load_more(s: &mut State) {
    let owner = s.store.me().to_owned();
    let journey = &mut s.features.activity.journey;
    if journey.loading || owner.is_empty() {
        return;
    }
    let Some((from_ms, to_ms)) =
        journey_model::page_window(&journey.listed, journey.loaded, journey.range)
    else {
        return;
    };
    journey.loading = true;
    let (generation, start) = (journey.generation, journey.loaded);
    let input = ActivityJourneyDayInput { owner_user_id: OwnerId::new(owner), from_ms, to_ms };
    s.backend.blocking(
        "activity_journey_visits",
        move |host| host.local_data().activity_journey_visits(input),
        move |s, result, _tx| {
            let journey = &mut s.features.activity.journey;
            if journey.generation != generation {
                return;
            }
            journey.loading = false;
            match result {
                Ok(page) => {
                    journey.loaded = start + PAGE_DAYS;
                    let mut visits = journey.visits.as_ref().clone();
                    journey_model::merge(&mut visits, page.clone());
                    journey.visits = Arc::new(visits);
                    resolve(s, &page);
                    photos(s, page);
                }
                // Not retried on its own: the sentinel would ask forever.
                Err(error) => {
                    journey.error = error;
                    journey.loaded = journey.listed.len();
                }
            }
        },
    );
}

/// World pictures and faces the visits do not carry.
fn resolve(s: &mut State, visits: &[ActivityJourneyVisit]) {
    let worlds = visits
        .iter()
        .filter(|visit| visit.world_image_url.is_empty())
        .map(|visit| visit.world_id.clone())
        .collect();
    load::worlds(s, worlds);
    let places = visits.iter().map(|visit| visit.location.as_str());
    crate::features::now::groups::want(s, places);
    let people: Vec<String> = visits
        .iter()
        .flat_map(|visit| &visit.companions)
        .filter(|p| p.is_friend || s.store.favorites.is_friend_favorite(&p.user_id))
        .map(|p| p.user_id.clone())
        .collect();
    load::pictures(s, people);
    let prefs = &s.features.activity.prefs;
    let (frames, nameplates) = (prefs.frames, prefs.nameplates);
    crate::features::now::decorations::want_for(s, frames, nameplates);
}

/// Shows one screenshot large: its thumbnail now, the whole picture once read.
pub fn preview(s: &mut State, shot: Shot) {
    let path = shot.path.clone();
    s.features.activity.journey.preview = Some(shot);
    let Some(Decoder(cache)) = s.features.activity.journey.cache.clone() else { return };
    s.backend.blocking(
        "activity_journey_preview",
        move |_host| {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            Ok::<_, String>((path, Arc::new(cache.load_scaled(bytes, 640.0, 2.0))))
        },
        |s, result, _tx| {
            let Ok((path, image)) = result else { return };
            let shown = s.features.activity.journey.preview.as_mut();
            if let Some(shot) = shown.filter(|shot| shot.path == path) {
                shot.full = Some(image);
            }
        },
    );
}

fn decode(host: &Host, cache: &ImageCache, path: &str) -> Option<Arc<rune::Image>> {
    let thumbnail = host.screenshots().ensure_thumbnail(path).ok()?;
    let bytes = std::fs::read(thumbnail).ok()?;
    Some(Arc::new(cache.load_scaled(bytes, 200.0, 2.0)))
}

fn found(host: &Host, cache: &ImageCache, window: ScreenshotWindowImages) -> Photos {
    let shots = window
        .images
        .into_iter()
        .map(|image| Shot {
            image: decode(host, cache, &image.path),
            full: None,
            path: image.path,
            name: image.file_name,
        })
        .collect();
    Photos { total: window.total, shots }
}

fn photos(s: &mut State, visits: Vec<ActivityJourneyVisit>) {
    if visits.is_empty() || !current_host_capabilities().screenshot_cache.available {
        return;
    }
    let Some(app) = s.backend.host().map(|host| host.app().clone()) else {
        return;
    };
    let journey = &mut s.features.activity.journey;
    let generation = journey.generation;
    let cache = journey
        .cache
        .get_or_insert_with(|| {
            Decoder(Arc::new(ImageCache::new(Arc::new(move || app.update(|_s, _tx| {})))))
        })
        .0
        .clone();
    s.backend.blocking(
        "screenshots_in_windows",
        move |host| {
            let windows: Vec<ScreenshotTimeWindow> = visits
                .iter()
                .map(|v| ScreenshotTimeWindow { from_ms: v.start_ms, to_ms: v.end_ms })
                .collect();
            let found_windows = host
                .screenshots()
                .screenshots_in_windows(&windows, PHOTOS)
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(
                visits
                    .iter()
                    .zip(found_windows)
                    .map(|(visit, window)| {
                        (journey_model::visit_key(visit), found(host, &cache, window))
                    })
                    .collect::<Vec<_>>(),
            )
        },
        move |s, result, _tx| {
            let journey = &mut s.features.activity.journey;
            if journey.generation != generation {
                return;
            }
            match result {
                Ok(list) => journey.photos.extend(list),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Picks up screenshots taken since the library was last read.
fn scan(s: &State) {
    if !current_host_capabilities().screenshot_cache.available {
        return;
    }
    s.backend.blocking(
        "start_screenshot_library_scan",
        |host| Ok::<_, String>(host.start_screenshot_library_scan(false).running),
        |s, result, _tx| match result {
            Ok(running) => s.features.activity.journey.scanning |= running,
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn scan_status(s: &mut State, payload: &serde_json::Value) {
    let running = payload["running"].as_bool().unwrap_or(false);
    let journey = &mut s.features.activity.journey;
    if running {
        journey.scanning = true;
    } else if std::mem::take(&mut journey.scanning) {
        let visits = journey.visits.as_ref().clone();
        photos(s, visits);
    }
}
