//! The mutual friends graph: who among your friends knows whom.

mod canvas;
mod card;
pub(crate) mod communities;
mod demo;
mod fetch;
pub(crate) mod layout;
mod legend;
mod load;
pub(crate) mod model;
mod person;
mod person_labels;
mod person_view;
mod settings;
#[cfg(test)]
mod tests;
pub(crate) mod tree;
mod view;

use std::collections::HashMap;
use std::sync::Arc;

use rune::{El, TextEdit, Tx};
use rune_kit::{Kit, ZoomPan};
use vrcx_0_contracts::mutual_graph::MutualGraphSnapshotOutput;

use super::Feature;
use crate::backend::events::Event;
use crate::mutual::{Filters, Layout};
use crate::state::{Route, State};

pub use demo::{demo, demo_dock, demo_person};
pub use fetch::fetch_now;
pub use person::{person_prepare, PersonMutual};
pub use person_view::person_view;

/// Whether a graph fetch is under way, for the other places that start one or
/// must not ask VRChat alongside it.
pub fn fetch_running(s: &State) -> bool {
    s.features.mutual.progress.running()
}

/// The view's zoom and pan. A copied state starts fitted again.
#[derive(Debug, Default)]
struct Zoom(ZoomPan);

impl Clone for Zoom {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The account the data below belongs to.
    owner: String,
    prefs_loaded: bool,
    settings: Layout,
    excluded: Vec<String>,
    snapshot: Option<Arc<MutualGraphSnapshotOutput>>,
    /// Bumped on every reload, so a late snapshot is dropped.
    generation: u64,
    loading: bool,
    error: String,
    /// Everyone who is drawn when nothing is filtered, and their places.
    scene: Arc<model::Scene>,
    at: Arc<Vec<[f32; 2]>>,
    size: [f32; 2],
    /// Counts layouts; the drawing is rebuilt when it moves.
    layout_generation: u64,
    revision: u64,
    laying_out: bool,
    filters: Filters,
    /// Which nodes of the scene pass the filters.
    shown: Arc<Vec<bool>>,
    search: TextEdit,
    selected: Option<String>,
    hovered: Option<String>,
    cross_only: bool,
    zoom: Zoom,
    /// The canvas as last measured.
    pane: [f32; 2],
    progress: fetch::Progress,
    /// Pictures of people who are not friends.
    pictures: HashMap<String, String>,
    /// Names of people the friends list does not have.
    names: HashMap<String, String>,
    settings_open: bool,
    exclude_search: TextEdit,
    /// A non-friend whose refresh waits to be confirmed.
    confirm: Option<String>,
    refreshing: Option<String>,
    /// The graph around one person, shown on their profile.
    person: person::Person,
    /// Whose graph the preview scene shows.
    preview_person: Option<String>,
    /// The preview at the width of the profile dock.
    preview_docked: bool,
}

pub static FEATURE: Feature =
    Feature { page, actions, overlays, opened, on_event, ..Feature::named("mutual") };

fn page(s: &State, k: &Kit, _layer: &mut Vec<El>, route: Route) -> Option<El> {
    (route == Route::ChartsMutual).then(|| view::build(s, k))
}

fn actions(s: &State, k: &Kit, _layer: &mut Vec<El>, route: Route) -> Vec<El> {
    if route != Route::ChartsMutual {
        return Vec::new();
    }
    view::actions(s, k)
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    demo::preview(s, k, layer);
    if s.route != Route::ChartsMutual {
        return;
    }
    if s.features.mutual.settings_open {
        settings::dialog(s, k, layer);
    }
    card::confirm(s, k, layer);
}

fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    if route == Route::ChartsMutual {
        load::enter(s);
    }
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name == "mutualGraphFetchStatus" {
        fetch::status(s, &event.payload);
    }
    let me = s.store.me().to_owned();
    let owner = &s.features.mutual.owner;
    if !owner.is_empty() && me != *owner {
        s.features.mutual = Slice::default();
    }
    // Opened before sign-in finished.
    if s.route == Route::ChartsMutual && s.features.mutual.owner.is_empty() && !me.is_empty() {
        load::enter(s);
    }
}
