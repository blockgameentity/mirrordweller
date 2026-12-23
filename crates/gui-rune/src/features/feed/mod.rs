//! The friends feed: what friends have been doing, as sentences, a table or
//! side-by-side columns.

mod actions;
mod avatar;
mod columns;
mod control;
mod demo;
mod details;
mod kind;
mod layout;
mod live;
mod names;
mod places;
mod prefs;
mod query;
mod row;
mod stream;
pub(crate) mod time;
mod view;

use std::collections::{BTreeMap, HashMap, HashSet};

use rune::{TextEdit, Tx};

pub use control::{show_people, show_person};
pub use demo::demo;

use super::Feature;
use crate::state::{Route, State};
use crate::store::Load;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    prefs: prefs::Prefs,
    load: Load,
    /// The list and table stream.
    main: stream::Stream,
    /// One stream per saved column, by column id.
    column_streams: BTreeMap<String, stream::Stream>,
    search: TextEdit,
    /// The search text that was committed with Enter.
    committed: String,
    scoped: Vec<String>,
    people_filter: TextEdit,
    date_from: String,
    date_to: String,
    picker: crate::ui::date_range::Picker,
    /// Live changes, kept to put on top of a query that was still running.
    replay: Vec<(i64, stream::Delta)>,
    /// Open rows, by row id.
    expanded: HashSet<String>,
    groups: places::Groups,
    /// The avatar picture being looked at: title and address.
    preview: Option<(String, String)>,
    /// Rows that just arrived, tinted for a moment.
    fresh: HashSet<String>,
    table_page: usize,
    names: names::Names,
    avatars: HashMap<String, avatar::Info>,
    menu: Option<view::MenuAt>,
    manager: Option<view::Draft>,
    /// Counts minutes, so relative times move on.
    tick: u64,
    ticking: bool,
    favorites_seen: u64,
    /// Nobody has ever seen a feed row here: show how to import history.
    welcome: bool,
    /// Whether this host reads VRChat's logs, so they can be imported.
    game_log_import: bool,
}

pub static FEATURE: Feature = Feature {
    page: view::page,
    actions: view::header_actions,
    overlays: view::overlays,
    opened,
    on_event: live::on_event,
    ..Feature::named("feed")
};

/// Drops what arrived live and was never read from the database, for when feed
/// history is turned off.
pub fn forget_live(s: &mut State) {
    let feed = &mut s.features.feed;
    feed.replay.clear();
    feed.fresh.clear();
    for stream in std::iter::once(&mut feed.main).chain(feed.column_streams.values_mut()) {
        stream.rows.retain(|row| row.row_id.is_some());
        stream.new_count = 0;
        stream.revision += 1;
    }
}

pub use view::latest;

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if route == Route::Feed {
        control::open(s, tx);
    }
}

#[cfg(test)]
mod tests;
