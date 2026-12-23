//! My sessions: the game log, as a list of world visits with who came and went,
//! or as a table of every entry.

mod actions;
mod control;
mod demo;
mod layout;
mod live;
mod model;
mod names;
mod prefs;
mod query;
pub(crate) mod time;
mod view;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use rune::{TextEdit, Tx};
use vrcx_0_application_game::GameLogSessionDto;
use vrcx_0_contracts::game_log_query::GameLogRowOutput;

use super::Feature;
use crate::state::{Route, State};
use crate::store::Load;

pub use demo::{demo, demo_table};

/// Below this the table is narrow.
const NARROW: f32 = 640.0;

impl Slice {
    fn narrow(&self) -> bool {
        self.table_width > 0.0 && self.table_width < NARROW
    }
}

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The saved settings.
    load: Load,
    prefs: prefs::Prefs,
    /// The query on screen.
    data: Load,
    sessions: Vec<GameLogSessionDto>,
    rows: Vec<GameLogRowOutput>,
    /// Answers to an older question are dropped.
    generation: u64,
    /// Bumped when the rows change, so the lists rebuild.
    revision: u64,
    search: TextEdit,
    /// The search text that was committed with Enter.
    committed: String,
    /// How many visits are asked for.
    limit: usize,
    /// Visits start closed after "Collapse all".
    closed_by_default: bool,
    /// Visits whose state differs from the default.
    toggled: HashSet<String>,
    /// Groups of arrivals that are open.
    open_groups: HashSet<String>,
    /// Visits with their video list hidden, and those showing all of it.
    videos_hidden: HashSet<String>,
    videos_all: HashSet<String>,
    table_page: usize,
    /// The list is scrolled to its newest entry.
    scrolled: bool,
    menu: Option<view::MenuAt>,
    picker: crate::ui::date_range::Picker,
    /// The entry being removed.
    deleting: Option<i64>,
    /// A live change is waiting to be read.
    live_pending: bool,
    live_running: bool,
    /// Counts half minutes, so the current visit's length moves on.
    tick: u64,
    ticking: bool,
    favorites_seen: u64,
    /// The account the rows belong to.
    owner: String,
    /// Group names looked up for locations without one.
    groups: HashMap<String, String>,
    /// The column a dragged heading would take the place of.
    drop_on: Option<layout::Col>,
    /// The table is this wide; narrow tables give up fixed columns.
    table_width: f32,
    /// Where the visit list and its scroll area were last drawn.
    scroll_top: f32,
    /// World names looked up for entries without one.
    worlds: HashMap<String, String>,
}

pub static FEATURE: Feature = Feature {
    page: view::page,
    actions: view::header_actions,
    overlays: view::overlays,
    opened,
    on_event: live::on_event,
    ..Feature::named("sessions")
};

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if route == Route::GameLog {
        control::open(s, tx);
    }
}
