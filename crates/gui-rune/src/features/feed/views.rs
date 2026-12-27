//! Switching between the feed's list, table and columns.

use super::control::{column_query, main_query, reload};
use super::prefs::{self, View};
use super::query::Query;
use super::stream::Stream;
use crate::feedcolumns::Column;
use crate::state::State;
use crate::store::Load;

pub fn set_view(s: &mut State, view: View) {
    s.features.feed.prefs.view = view;
    prefs::save_view(s);
    s.ui.open = None;
    // Lists that already answer the right question stay, live entries and all.
    if !loaded(s) {
        reload(s);
    }
}

/// Whether every list the current view shows is there for the current filters.
fn loaded(s: &State) -> bool {
    let current = |stream: Option<&Stream>, query: Query| {
        stream.is_some_and(|stream| stream.load == Load::Ready && stream.query == query)
    };
    if s.features.feed.prefs.view != View::Columns {
        return current(Some(&s.features.feed.main), main_query(s));
    }
    s.features.feed.prefs.columns.iter().all(|column| {
        current(s.features.feed.column_streams.get(&column.id), column_query(s, column))
    })
}

/// Saves the columns and reloads them.
pub fn set_columns(s: &mut State, list: Vec<Column>) {
    s.features.feed.prefs.columns = list;
    prefs::save_columns(s);
    s.features.feed.column_streams.clear();
    reload(s);
}
