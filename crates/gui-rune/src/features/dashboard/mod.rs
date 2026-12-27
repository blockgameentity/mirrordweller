//! Dashboards: the user's own pages of widgets and embedded pages.

mod data;
mod demo;
mod editor;
mod embed;
mod grid;
mod instance;
mod lists;
mod model;
mod names;
mod panel;
mod picker;
mod place;
mod roster;
mod storage;
#[cfg(test)]
mod tests;
mod view;
mod widget;

use std::collections::{BTreeMap, HashMap};

use rune::Tx;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};
use crate::store::Load;

pub use demo::demo;

/// A panel by its row and place in the row.
pub(crate) type Address = (usize, usize);

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The account `boards` were read for.
    owner: String,
    load: Load,
    boards: Vec<model::Board>,
    /// The dashboard on screen.
    current: String,
    draft: Option<storage::Draft>,
    /// Editing was asked for before the dashboards were read.
    edit_when_read: bool,
    /// The panel the selector is choosing for.
    picker: Option<Address>,
    /// The widget whose settings are open.
    menu: Option<Address>,
    /// The open right-click menu of a place.
    place: Option<place::Menu>,
    sizes: BTreeMap<String, model::Sizes>,
    prefs: storage::Prefs,
    data: HashMap<data::Query, data::Cell>,
    favorites_seen: u64,
    ticking: bool,
    /// Counts half minutes, so timers move on.
    ticks: u64,
    /// Width and height of the space the rows share.
    area: [f32; 2],
}

pub static FEATURE: Feature = Feature {
    page: view::page,
    actions: view::actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("dashboard")
};

fn overlays(s: &State, k: &rune_kit::Kit, layer: &mut Vec<rune::El>) {
    picker::overlay(s, k, layer);
    place::overlay(s, k, layer);
}

/// Shows the dashboard `id`, for a pin or a link that names one.
pub fn select(s: &mut State, id: &str, tx: &mut Tx) {
    let slice = &mut s.features.dashboard;
    if slice.current != id {
        id.clone_into(&mut slice.current);
        slice.draft = None;
        slice.picker = None;
        slice.menu = None;
    }
    settle(s, tx);
}

/// Starts editing the dashboard on screen.
pub fn edit(s: &mut State) {
    storage::edit(s);
}

/// The dashboard on screen: the draft while editing.
fn shown(s: &State) -> Option<&model::Board> {
    let slice = &s.features.dashboard;
    match &slice.draft {
        Some(draft) => Some(&draft.board),
        None => slice.boards.iter().find(|board| board.id == slice.current),
    }
}

/// The width the rows share: the page's own until they were measured.
fn room(s: &State) -> f32 {
    let measured = s.features.dashboard.area[0];
    if measured > 0.0 { measured } else { crate::shell::page_width(s) }
}

/// How wide the panel at `at` is drawn.
fn panel_width(s: &State, at: Address) -> f32 {
    let slice = &s.features.dashboard;
    let whole = room(s);
    let narrow = whole < grid::BESIDE;
    // Less the space at its sides, and the settings beside the rows while editing.
    let whole = match slice.draft.is_some() {
        true if whole >= editor::WIDE => whole - editor::SIDE - 40.0,
        true => whole - 40.0,
        false => whole - 24.0,
    };
    let Some(row) = shown(s).and_then(|board| board.rows.get(at.0)) else { return whole };
    if row.panels.len() < 2 || row.vertical || narrow {
        return whole;
    }
    let first = slice.sizes.get(&slice.current).map_or(50.0, |sizes| sizes.first_share(&row.key()));
    (whole - 8.0) * if at.1 == 0 { first } else { 100.0 - first } / 100.0
}

/// After anything changed what is shown: loads what it now needs.
fn settle(s: &mut State, tx: &mut Tx) {
    let slice = &mut s.features.dashboard;
    if slice.current.is_empty() {
        if let Some(first) = slice.boards.first() {
            slice.current.clone_from(&first.id);
        }
    }
    embed::open(s, tx);
    data::ensure(s);
    data::tick(s);
}

fn owner_changed(s: &mut State) {
    let me = s.store.me().to_owned();
    if s.features.dashboard.owner != me {
        s.features.dashboard = Slice { owner: me, ..Slice::default() };
    }
}

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if route != Route::Dashboard {
        return;
    }
    owner_changed(s);
    data::invalidate(s, |_| true);
    storage::load(s, tx);
    if s.features.dashboard.load == Load::Ready {
        settle(s, tx);
    }
}

fn on_event(s: &mut State, event: &Event, _: &mut Tx) {
    if s.signed_in && s.features.dashboard.load == Load::Ready {
        data::on_event(s, event);
    }
}

/// Whether a panel on screen holds `route`'s page.
pub(crate) fn embeds(s: &State, route: Route) -> bool {
    s.visible_route() == Route::Dashboard && embed::shown_routes(s).contains(&route)
}
