//! Activity patterns: how much and when the user plays, where, and with whom,
//! plus the day-by-day journey.

mod control;
mod demo;
mod journey;
mod journey_load;
mod journey_model;
mod journey_people;
mod journey_row;
mod load;
mod model;
mod overview;
mod parts;
mod people;
mod places;
mod range;
mod rhythm;
mod stats;
#[cfg(test)]
mod tests;
mod time;
mod toolbar;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use rune::{El, Tx};
use rune_kit::Kit;
use vrcx_0_contracts::activity_page::ActivityPageView;
use vrcx_0_contracts::AvatarUsageRow;

use super::Feature;
use crate::activity::{WindowOverride, DEFAULT_COMPANION_ORDER, DEFAULT_RANGE};
use crate::backend::events::Event;
use crate::state::{Route, State};

pub use demo::{demo, demo_journey};
pub use model::{Density, Mode, Prefs};

/// A world as the lists name and picture it.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub name: String,
    pub image_url: String,
    pub author: String,
}

/// A mutual friend shown under a frequent stranger.
#[derive(Debug, Clone)]
pub struct Mutual {
    pub name: String,
    pub image_url: String,
}

/// What this feature remembers.
#[derive(Debug, Clone)]
pub struct Slice {
    /// The account the data below belongs to.
    owner: String,
    prefs: Prefs,
    window: Option<WindowOverride>,
    /// Bumped on every reload, so a late answer is dropped.
    generation: u64,
    view: Option<Arc<ActivityPageView>>,
    loading: bool,
    error: String,
    heatmap: Vec<f64>,
    avatars: Vec<AvatarUsageRow>,
    worlds: HashMap<String, World>,
    /// Pictures of people who are not friends.
    pictures: HashMap<String, String>,
    mutuals: HashMap<String, Vec<Mutual>>,
    /// Ids already asked for, so a failure is not retried on every draw.
    asked: HashSet<String>,
    /// The expanded details.
    expanded: HashSet<&'static str>,
    picker: Option<range::Picker>,
    journey: journey_load::Journey,
}

impl Default for Slice {
    fn default() -> Self {
        Self {
            owner: String::new(),
            prefs: Prefs {
                loaded: false,
                mode: Mode::Overview,
                range: DEFAULT_RANGE,
                order: DEFAULT_COMPANION_ORDER,
                show_home: false,
                density: Density::Standard,
                week_start: 1,
                iso_dates: false,
                hour12: false,
                frames: true,
                nameplates: true,
            },
            window: None,
            generation: 0,
            view: None,
            loading: false,
            error: String::new(),
            heatmap: Vec::new(),
            avatars: Vec::new(),
            worlds: HashMap::new(),
            pictures: HashMap::new(),
            mutuals: HashMap::new(),
            asked: HashSet::new(),
            expanded: HashSet::new(),
            picker: None,
            journey: journey_load::Journey::default(),
        }
    }
}

pub static FEATURE: Feature =
    Feature { page, actions, opened, on_event, ..Feature::named("activity") };

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    if route != Route::Activity {
        return None;
    }
    let content = match s.features.activity.prefs.mode {
        Mode::Overview => overview::build(s, k),
        Mode::Journey => journey::build(s, k, layer),
    };
    Some(crate::ui::page("activity", Some(toolbar::build(s, k, layer)), content))
}

fn actions(s: &State, k: &Kit, _layer: &mut Vec<El>, route: Route) -> Vec<El> {
    if route != Route::Activity {
        return Vec::new();
    }
    vec![toolbar::refresh(s, k)]
}

fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    if route == Route::Activity {
        load::enter(s);
    }
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name == "screenshotLibraryScanStatus" {
        journey_load::scan_status(s, &event.payload);
    }
    // Another account signed in: nothing of the old one may stay.
    let me = s.store.me().to_owned();
    if !s.features.activity.owner.is_empty() && me != s.features.activity.owner {
        let prefs = s.features.activity.prefs.clone();
        s.features.activity = Slice { prefs, ..Slice::default() };
        if s.route == Route::Activity && !me.is_empty() {
            load::reload(s, false);
        }
    }
}
