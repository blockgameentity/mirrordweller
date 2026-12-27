//! "Visited": the instances someone has been in, as a searchable history or
//! one day at a time.

use chrono::NaiveDate;
use rune::{TextEdit, Tx};

use super::dates::{Picker, Range};
use super::visit;
use crate::instancehistory as ranges;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

pub mod day;
pub mod day_view;
pub mod host;
pub mod link;
pub mod list;
pub mod model;
mod people;
mod row_menu;
pub mod view;

use model::{Sort, Visit};

#[derive(Debug, Clone, Default)]
pub struct Visited {
    pub day_mode: bool,
    /// Whose history; empty is one's own.
    pub user_id: String,
    pub user_name: String,
    pub people_query: TextEdit,
    /// Everyone on record, read when the picker opens.
    pub known: Vec<(String, String)>,
    pub search: TextEdit,
    pub range: Range,
    /// Where `range` came from.
    pub source: Option<ranges::Source>,
    pub picker: Picker,
    pub sort: Sort,
    pub ascending: bool,
    pub rows: Vec<Visit>,
    pub load: Load,
    pub generation: u64,
    pub day: day::Day,
    pub details: Option<visit::Details>,
    /// The visit whose menu is open, and where it was asked for.
    pub menu: Option<(Visit, rune::PointerPress)>,
    pub width: f32,
    /// The visit a link asked for: location and when it was left.
    pub pending: Option<(String, i64)>,
}

impl Visited {
    pub fn target(&self, me: &str) -> String {
        if self.user_id.is_empty() {
            me.to_owned()
        } else {
            self.user_id.clone()
        }
    }

    fn range_state(&self) -> ranges::State {
        ranges::State { range: self.range, source: self.source.unwrap_or(ranges::Source::None) }
    }

    fn set_state(&mut self, state: ranges::State) {
        self.range = state.range;
        self.source = Some(state.source);
    }

    pub fn user_chose_range(&self) -> bool {
        self.source == Some(ranges::Source::User)
    }

    /// Own history starts at the last thirty days, others' at everything.
    pub fn scope_range(&mut self, is_self: bool, now_ms: i64) {
        let state = ranges::scoped_range(self.day_mode, is_self, self.range_state(), now_ms);
        self.set_state(state);
    }

    pub fn clear_range(&mut self, is_self: bool, now_ms: i64) {
        self.set_state(ranges::cleared_range(self.day_mode, is_self, now_ms));
    }

    pub fn refresh_range(&mut self, now_ms: i64) {
        let state = ranges::refresh_default(self.range_state(), now_ms);
        self.set_state(state);
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn is_self(s: &State) -> bool {
    s.features.worlds.visited.target(s.store.me()) == s.store.me()
}

pub fn set_target(s: &mut State, id: &str, name: &str) {
    s.ui.open = None;
    let me = s.store.me().to_owned();
    let page = &mut s.features.worlds.visited;
    page.user_id = if id == me { String::new() } else { id.to_owned() };
    page.user_name = name.to_owned();
    page.people_query = TextEdit::default();
    page.day.selected = None;
    page.scope_range(page.user_id.is_empty(), now_ms());
    host::load(s);
}

pub fn set_mode(s: &mut State, day_mode: bool) {
    let own = is_self(s);
    let page = &mut s.features.worlds.visited;
    if page.day_mode == day_mode {
        return;
    }
    page.day_mode = day_mode;
    page.scope_range(own, now_ms());
    host::load(s);
}

pub fn set_range(s: &mut State, range: Range, _tx: &mut Tx) {
    if crate::instancehistory::is_empty(range) {
        return clear_range(s);
    }
    let page = &mut s.features.worlds.visited;
    page.range = range;
    page.source = Some(ranges::Source::User);
    host::load(s);
}

pub fn clear_range(s: &mut State) {
    let own = is_self(s);
    s.features.worlds.visited.clear_range(own, now_ms());
    host::load(s);
}

pub fn clear_filters(s: &mut State) {
    s.features.worlds.visited.search = TextEdit::default();
    if s.features.worlds.visited.user_chose_range() {
        clear_range(s);
    }
}

pub fn refresh(s: &mut State) {
    s.features.worlds.visited.refresh_range(now_ms());
    host::load(s);
}

pub fn set_day(s: &mut State, day: NaiveDate) {
    s.ui.open = None;
    s.features.worlds.visited.day.selected = Some(day);
    host::load_day(s);
}

/// Asks, then removes the record of one visit.
pub fn ask_delete(s: &mut State, visit: Visit) {
    let when = super::util::written(visit.joined_ms(), crate::i18n::moment::recent);
    s.ui.confirm = Some(
        Confirm::new(
            crate::i18n::display("dialog.previous_instances_table.modal.delete_instance_record"),
            format!("{} \u{b7} {when}", list::parts(s, &visit).0),
            crate::i18n::display("common.actions.delete"),
            move |s: &mut State, _tx: &mut Tx| host::delete(s, visit.clone()),
        )
        .danger(),
    );
}

/// Where the shared visit panel finds this page's details.
pub const PLACE: visit::Place = visit::Place {
    get: |s| s.features.worlds.visited.details.as_ref(),
    get_mut: |s| s.features.worlds.visited.details.as_mut(),
    close: |s| s.features.worlds.visited.details = None,
    leave: |_| {},
    width: |s| {
        let width = s.features.worlds.visited.width;
        // What the list leaves when both are shown.
        if width >= view::SPLIT { width - view::list_width(width) } else { width }
    },
};

/// Shows the details of `chosen`.
pub fn show(s: &mut State, chosen: Visit) {
    let previous = s.features.worlds.visited.details.take();
    let details = visit::start(s, chosen, previous.as_ref());
    s.features.worlds.visited.details = Some(details);
    visit::load(s, PLACE);
}
