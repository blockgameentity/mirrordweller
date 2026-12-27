//! Friendship history: who was added and removed, renames and rank changes.

mod data;
mod demo;
mod menus;
mod model;
mod page;
mod phone;

use std::collections::{HashMap, HashSet};

use rune::{PointerPress, TextEdit};
pub use demo::demo;
pub use data::cancel_lookups;
pub use page::{actions, page};

use model::{Entry, UNKNOWN, parse_types, real_name};

use rune_kit::SortDir;
use crate::ui::table_layout::Format;
use crate::ui::table_layout::kit::{Kept, Persisted};
use crate::features::people::host::Prefs;
use crate::state::{Route, State as App};
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub owner: String,
    rows: Vec<Entry>,
    /// Indices into `rows` that pass the search, in order.
    shown: Vec<usize>,
    load: Load,
    search: TextEdit,
    /// The committed search text.
    query: String,
    types: Vec<String>,
    /// Committed local days, `YYYY-MM-DD` or empty.
    from: String,
    to: String,
    picker: crate::ui::date_range::Picker,
    target: Option<(String, String)>,
    /// Bumped by every new question, so a late answer is dropped.
    request: u64,
    lookups: u64,
    cursor: Option<(String, i64)>,
    /// Set once the newest entries were dropped to hold the table size.
    window_before: Option<(String, i64)>,
    /// Name lookups still out, so leaving can stop them.
    pending: Vec<String>,
    has_more: bool,
    loading_older: bool,
    older_failed: bool,
    names: HashMap<String, String>,
    attempted: HashSet<String>,
    deleting: Option<String>,
    detail: String,
    grid: Kept<Columns>,
    menu: Option<(String, PointerPress)>,
}

impl State {
    pub fn for_account(owner: String, old: &Self) -> Self {
        Self {
            owner,
            types: old.types.clone(),
            grid: old.grid.clone(),
            request: old.request + 1,
            ..Self::default()
        }
    }

    /// Searching lists every match at once, with no paging.
    fn searching(&self) -> bool {
        !self.query.trim().is_empty() || !self.from.is_empty() || !self.to.is_empty()
    }

    fn row(&self, at: usize) -> Option<&Entry> {
        self.shown.get(at).and_then(|index| self.rows.get(*index))
    }

    fn by_key(&self, key: &str) -> Option<&Entry> {
        self.rows.iter().find(|row| row.key() == key)
    }
}

/// The name to show: the entry's, the friend's, a looked up one, or "Unknown".
fn name_of(s: &App, row: &Entry) -> String {
    let id = &row.user_id;
    real_name(&row.display_name, id)
        .or_else(|| s.store.roster.friends.get(id).and_then(|f| real_name(&f.name, id)))
        .or_else(|| s.features.people.log.names.get(id).map(String::as_str))
        .unwrap_or(UNKNOWN)
        .to_owned()
}

fn refilter(s: &mut App) {
    let log = &s.features.people.log;
    let needle = log.query.trim().to_lowercase();
    let mut shown: Vec<usize> = log
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| needle.is_empty() || name_of(s, row).to_lowercase().contains(&needle))
        .map(|(index, _)| index)
        .collect();
    // Paged history stays in the database's order; only search results re-sort.
    if log.searching() {
        let (column, dir) = log
            .grid
            .table
            .sort()
            .map_or(("created_at", SortDir::Descending), |(c, d)| (c, d));
        shown.sort_by(|a, b| model::compare(&log.rows[*a], &log.rows[*b], column, dir));
    }
    s.features.people.log.shown = shown;
}

pub fn open(s: &mut App) {
    data::load(s, false);
}

/// The history gained entries.
pub fn changed(s: &mut App) {
    let log = &s.features.people.log;
    if crate::features::route_on_screen(s, Route::FriendLog) && !log.searching() && log.window_before.is_none() {
        data::load(s, true);
    }
}

pub fn apply_filters(s: &mut App, raw: Option<&str>, previous: &Prefs) {
    let types = parse_types(raw);
    let hide_changed = previous.hide_unfriends != s.features.people.prefs.hide_unfriends;
    let log = &mut s.features.people.log;
    if log.types == types && !hide_changed {
        return;
    }
    log.types = types;
    if crate::features::route_on_screen(s, Route::FriendLog) {
        data::load(s, false);
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Columns;

const FORMAT: Format = Format {
    columns: &["created_at", "type", "displayName", "action"],
    hideable: &["created_at", "type", "displayName", "action"],
    sortable: &["created_at", "type"],
    default_sort: Some(("created_at", true)),
    ..Format::DEFAULT
};

impl Columns {
    pub const STORAGE: &'static str = "vrcx-0:table:friendLog";
}

impl Persisted for Columns {
    fn name(self) -> &'static str {
        "friend-log"
    }

    fn storage(self) -> String {
        Self::STORAGE.to_owned()
    }

    fn format(self) -> &'static Format {
        &FORMAT
    }

    fn label(self, id: &str) -> String {
        let key = match id {
            "created_at" => "date",
            "displayName" => "user",
            other => other,
        };
        crate::i18n::display(&format!("table.friendLog.{key}"))
    }

    fn kept(self, s: &App) -> &Kept<Self> {
        &s.features.people.log.grid
    }

    fn kept_mut(self, s: &mut App) -> &mut Kept<Self> {
        &mut s.features.people.log.grid
    }

    // Paged history is always newest first; only search results re-sort.
    fn sorts(self, s: &App, id: &str) -> bool {
        s.features.people.log.searching() && FORMAT.sortable.contains(&id)
    }

    fn resorted(self, s: &mut App) {
        refilter(s);
    }
}

#[cfg(test)]
mod tests;
