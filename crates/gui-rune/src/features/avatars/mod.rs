//! Avatars, "Mine": the signed-in user's avatars and the licensed ones, as a
//! picture grid or a table. Wearing and the owner's edits live here too, so the
//! avatar panel (`avatarview`) does them the same way.

mod actions;
mod content;
mod demo;
mod details;
mod editor;
mod filters;
mod grid;
mod layout;
mod load;
mod localtest;
mod menu;
mod model;
mod page;
mod phone;
mod picture;
mod table;
mod tags;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use rune::{PointerPress, TextEdit, Tx};

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};
use crate::store::Load;

pub use actions::{Impostor, answer, delete, impostor, set_release, wear, wear_fallback};
pub use picture::read as read_picture;
pub use table::{rank_colour, rank_label};
pub use demo::{demo, demo_content, demo_local, demo_purchased, demo_table, demo_tags};
pub use editor::{edit_content_tags, edit_details, manage_tags};
pub use model::{Row, Tag, date_text, local_tags, time_text};
pub use picture::pick as change_picture;
pub use tags::{colour, tag_chip};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Own,
    Licensed,
}

/// What this feature remembers.
#[derive(Debug, Clone)]
pub struct Slice {
    /// Whose avatars these are.
    owner: String,
    prefs_loaded: bool,
    view: layout::View,
    density: layout::Density,
    table: layout::Table,
    source: Source,
    has_licensed: bool,
    rows: Vec<Row>,
    load: Load,
    /// Bumped per load, so a late answer for another list is dropped.
    generation: u64,
    /// The avatar worn when the list was read; time spent moves with a change.
    worn: String,
    /// Indices into `rows`, filtered and sorted.
    shown: Vec<usize>,
    tags: Vec<String>,
    search: TextEdit,
    filters: model::Filters,
    /// The page's width, which sets how many cards fit.
    width: f32,
    /// Avatars with a change on its way to VRChat.
    busy: HashSet<String>,
    menu: Option<(String, PointerPress)>,
    editor: Option<editor::Editor>,
    editor_generation: u64,
    saving: bool,
    fields: editor::Fields,
    local: Option<localtest::Local>,
}

impl Default for Slice {
    fn default() -> Self {
        Self {
            owner: String::new(),
            prefs_loaded: false,
            view: layout::View::default(),
            density: layout::Density::default(),
            table: layout::fresh(),
            source: Source::default(),
            has_licensed: false,
            rows: Vec::new(),
            load: Load::Idle,
            generation: 0,
            worn: String::new(),
            shown: Vec::new(),
            tags: Vec::new(),
            search: TextEdit::default(),
            filters: model::Filters::default(),
            width: 0.0,
            busy: HashSet::new(),
            menu: None,
            editor: None,
            editor_generation: 0,
            saving: false,
            fields: editor::Fields::default(),
            local: None,
        }
    }
}

pub static FEATURE: Feature = Feature {
    page: page::view,
    actions: page::actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("avatars")
};

/// The avatar the signed-in user wears.
#[must_use]
pub fn current_avatar(s: &State) -> &str {
    s.store
        .session
        .as_ref()
        .and_then(|session| session.user.get("currentAvatar"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
}

/// Whether a change to the avatar `id` is on its way.
#[must_use]
pub fn is_busy(s: &State, id: &str) -> bool {
    s.features.avatars.busy.contains(id)
}

/// The listed row for `id`, if the page has read one.
#[must_use]
pub fn row<'a>(s: &'a State, id: &str) -> Option<&'a Row> {
    s.features.avatars.rows.iter().find(|row| row.id == id)
}

/// Re-runs the filters and the sort over the rows.
fn refilter(s: &mut State) {
    let slice = &mut s.features.avatars;
    slice.shown = model::visible(
        &slice.rows,
        &slice.filters,
        &slice.search.text,
        layout::sort(&slice.table.table),
    );
    slice.tags = model::all_tags(&slice.rows);
}

/// VRChat answered a change with the avatar as it now is.
fn changed(s: &mut State, avatar: &serde_json::Value) {
    for row in &mut s.features.avatars.rows {
        row.merge(avatar);
    }
    refilter(s);
    crate::features::avatarview::changed(s, avatar);
}

fn opened(s: &mut State, route: Route, _: &mut Tx) {
    if route != Route::MyAvatars {
        return;
    }
    let owner = s.store.me().to_owned();
    if s.features.avatars.owner != owner {
        let keep = &s.features.avatars;
        let (view, density, table, prefs_loaded, width) = (
            keep.view,
            keep.density,
            keep.table.clone(),
            keep.prefs_loaded,
            keep.width,
        );
        let generation = keep.generation + 1;
        s.features.avatars = Slice {
            owner,
            view,
            density,
            table,
            prefs_loaded,
            width,
            generation,
            ..Slice::default()
        };
    }
    layout::load(s);
    let slice = &s.features.avatars;
    let stale = slice.source == Source::Own && slice.worn != current_avatar(s);
    if matches!(slice.load, Load::Idle | Load::Failed(_)) {
        load::load(s);
        load::probe_licensed(s);
    } else if stale {
        load::load(s);
    }
}

fn on_event(s: &mut State, _: &Event, _: &mut Tx) {
    let slice = &s.features.avatars;
    if crate::features::route_on_screen(s, Route::MyAvatars)
        && slice.load == Load::Ready
        && slice.source == Source::Own
        && slice.owner == s.store.me()
        && slice.worn != current_avatar(s)
    {
        load::load(s);
    }
}

fn overlays(s: &State, k: &rune_kit::Kit, layer: &mut Vec<rune::El>) {
    editor::overlay(s, k, layer);
    localtest::overlay(s, k, layer);
}
