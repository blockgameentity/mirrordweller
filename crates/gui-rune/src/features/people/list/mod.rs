//! All friends: a sortable, searchable table of everything known about them.

mod actions;
mod cells;
mod data;
pub(crate) mod language;
pub mod layout;
mod loads;
mod menus;
mod page;
pub mod row;

use std::collections::HashSet;

use rune::{PointerPress, TextEdit};
use rune_kit::SortDir;

pub use loads::{mutual_fetch_status, profile_load_status};
pub use data::load as reload_details;
pub use page::{actions, page};
use layout::Friends;
use row::{Extras, Row};

use crate::ui::table_layout::kit::Kept;
use crate::state::{Route, State as App};

#[derive(Debug, Clone, Default)]
pub struct State {
    pub owner: String,
    pub extras: Extras,
    /// The friends `extras` was last read for.
    detailed: HashSet<String>,
    pub all: Vec<Row>,
    /// Indices into `all`, filtered and in order.
    pub shown: Vec<usize>,
    pub search: TextEdit,
    pub scopes: Vec<&'static str>,
    pub favorites_only: bool,
    pub bulk: bool,
    pub selected: HashSet<String>,
    /// Friends being unfriended right now.
    pub busy: HashSet<String>,
    pub bulk_running: bool,
    pub grid: Kept<Friends>,
    pub menu: Option<(String, PointerPress)>,
    pub profiles: loads::Profiles,
    pub mutual: loads::Mutual,
}

impl State {
    pub fn for_account(owner: String, old: &Self) -> Self {
        Self { owner, grid: old.grid.clone(), ..Self::default() }
    }

    pub fn row(&self, at: usize) -> Option<&Row> {
        self.shown.get(at).and_then(|index| self.all.get(*index))
    }

    pub fn by_id(&self, id: &str) -> Option<&Row> {
        self.all.iter().find(|row| row.id == id)
    }
}

pub fn open(s: &mut App) {
    rebuild(s);
    data::load(s);
}


pub fn overlays(s: &App, k: &rune_kit::Kit, layer: &mut Vec<rune::El>) {
    loads::overlays(s, k, layer);
}

/// The roster moved: redo the table if it is on screen.
pub fn roster_changed(s: &mut App) {
    if !crate::features::route_on_screen(s, Route::FriendList) {
        return;
    }
    rebuild(s);
    let known = &s.features.people.list.detailed;
    if s.store.roster.friends.keys().any(|id| !known.contains(id)) {
        data::load(s);
    }
}

/// Rows from the roster and the extras, then the filters.
pub fn rebuild(s: &mut App) {
    let list = &mut s.features.people.list;
    list.all = s.store.roster.friends.values().map(|f| Row::new(f, &list.extras)).collect();
    refilter(s);
}

pub fn refilter(s: &mut App) {
    let favorites = &s.store.favorites;
    let list = &mut s.features.people.list;
    let prepared = row::PreparedQuery::new(&list.search.text, &list.scopes);
    let only = list.favorites_only && favorites.load == crate::store::Load::Ready;
    let mut shown: Vec<usize> = list
        .all
        .iter()
        .enumerate()
        .filter(|(_, row)| !only || favorites.is_friend_favorite(&row.id))
        .filter(|(_, row)| prepared.matches(row))
        .map(|(index, _)| index)
        .collect();
    let (column, dir) = list
        .grid
        .table
        .sort()
        .map_or(("friendNumber".to_owned(), SortDir::Descending), |(c, d)| (c.to_owned(), d));
    let all = &list.all;
    shown.sort_by(|a, b| dir.apply(row::compare(&all[*a], &all[*b], &column)));
    // A hidden row must not stay selected for a bulk action.
    let visible: HashSet<&str> = shown.iter().map(|index| all[*index].id.as_str()).collect();
    list.selected.retain(|id| visible.contains(id.as_str()));
    list.shown = shown;
}

pub fn toggle_selected(s: &mut App, id: &str) {
    let selected = &mut s.features.people.list.selected;
    if !selected.remove(id) {
        selected.insert(id.to_owned());
    }
}
