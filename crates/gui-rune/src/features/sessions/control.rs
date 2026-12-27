//! Loading and every change to what is shown.

use std::time::Duration;

use rune::{TextEdit, Tx};

use super::prefs::{self, Prefs, View};
use super::query::{self, Answer, LIMIT_MAX, PAGE};
use super::{live, model};
use crate::state::State;
use crate::store::Load;

/// The route became visible: read the settings, then the entries.
pub fn open(s: &mut State, _tx: &mut Tx) {
    live::start_clock(s);
    if s.features.sessions.load != Load::Ready {
        s.features.sessions.load = Load::Loading;
    }
    s.backend.blocking(
        "game_log_settings",
        |host| Ok::<_, String>(prefs::read(host)),
        |s, result: Result<Prefs, String>, _tx| match result {
            Ok(prefs) => {
                s.features.sessions.prefs = prefs;
                // A phone has no room for the table's columns.
                if crate::shell::is_phone(s) {
                    s.features.sessions.prefs.view = View::Sessions;
                }
                s.features.sessions.load = Load::Ready;
                reload(s);
            }
            Err(error) => s.features.sessions.load = Load::Failed(error),
        },
    );
}

/// Whether a favourites filter waits for the favourites to arrive.
pub fn waits_for_favorites(s: &State) -> bool {
    s.features.sessions.prefs.filter().favorites_only && s.store.favorites.load != Load::Ready
}

/// Asks again for what is on screen.
pub fn reload(s: &mut State) {
    let me = s.store.me().to_owned();
    let favorites = s.store.favorites.revision;
    let waits = waits_for_favorites(s);
    let slice = &mut s.features.sessions;
    slice.generation += 1;
    slice.favorites_seen = favorites;
    slice.limit = slice.limit.max(PAGE);
    if slice.owner != me || waits {
        slice.sessions.clear();
        slice.rows.clear();
        slice.revision += 1;
        slice.owner.clone_from(&me);
    }
    if me.is_empty() || waits {
        slice.data = Load::Idle;
        return;
    }
    slice.data = Load::Loading;
    query::read(s);
}

/// A new question starts from the top.
fn restart(s: &mut State) {
    let slice = &mut s.features.sessions;
    slice.limit = PAGE;
    slice.sessions.clear();
    slice.rows.clear();
    slice.revision += 1;
    slice.scrolled = false;
    slice.menu = None;
    reload(s);
}

pub fn landed(s: &mut State, result: Result<Answer, String>, _tx: &mut Tx) {
    let slice = &mut s.features.sessions;
    slice.revision += 1;
    match result {
        Ok(Answer::Sessions(sessions)) => {
            slice.sessions = sessions;
            slice.rows.clear();
            slice.data = Load::Ready;
        }
        Ok(Answer::Rows(mut rows)) => {
            let (column, descending) = slice.prefs.layout.sort;
            model::sort_rows(&mut rows, column == super::layout::Col::Type, descending);
            slice.rows = rows;
            slice.sessions.clear();
            slice.data = Load::Ready;
        }
        Err(error) => {
            slice.sessions.clear();
            slice.rows.clear();
            slice.data = Load::Failed(error);
        }
    }
    super::names::resolve(s);
    live::drain(s);
}

pub fn set_view(s: &mut State, view: View) {
    if s.features.sessions.prefs.view == view {
        return;
    }
    let slice = &mut s.features.sessions;
    slice.prefs.view = view;
    expand_all(s, true);
    prefs::save_view(s);
    restart(s);
}

pub fn commit_search(s: &mut State, text: String) {
    // Kept when already in the field, so the caret stays where it is.
    if s.features.sessions.search.text != text {
        s.features.sessions.search = TextEdit::new(text.clone());
    }
    if s.features.sessions.committed != text {
        s.features.sessions.committed = text;
        restart(s);
    }
}

/// Searches once the typing pauses; an emptied field ends the search at once.
pub fn typed(s: &mut State) {
    let text = s.features.sessions.search.text.clone();
    if text.is_empty() {
        commit_search(s, text);
        return;
    }
    s.backend.call_if(
        "debounce",
        |_| async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            Ok::<_, String>(())
        },
        move |s, _: Result<(), String>, _| {
            if s.features.sessions.search.text == text {
                commit_search(s, text);
                true
            } else {
                false
            }
        },
    );
}

pub fn set_kinds(s: &mut State, kinds: Vec<&'static str>) {
    let offered = s.features.sessions.prefs.kinds_offered();
    // Picking every kind is the same as picking none.
    let mut next: Vec<&'static str> =
        offered.iter().copied().filter(|kind| kinds.contains(kind)).collect();
    if next.len() == offered.len() {
        next.clear();
    }
    s.features.sessions.prefs.filter_mut().kinds = next;
    prefs::save_filters(s);
    restart(s);
}

pub fn toggle_kind(s: &mut State, kind: &'static str) {
    let mut kinds = s.features.sessions.prefs.filter().kinds.clone();
    match kinds.iter().position(|it| *it == kind) {
        Some(at) => {
            kinds.remove(at);
        }
        None => kinds.push(kind),
    }
    set_kinds(s, kinds);
}

pub fn toggle_favorites_only(s: &mut State) {
    let filter = s.features.sessions.prefs.filter_mut();
    filter.favorites_only = !filter.favorites_only;
    prefs::save_filters(s);
    restart(s);
}

pub fn set_dates(s: &mut State, from: String, to: String) {
    s.features.sessions.prefs.date_from = from;
    s.features.sessions.prefs.date_to = to;
    prefs::save_dates(s);
    restart(s);
}

/// Whether anything narrows what is shown.
pub fn is_filtered(s: &State) -> bool {
    let slice = &s.features.sessions;
    let filter = slice.prefs.filter();
    let dated = slice.prefs.view == View::Sessions
        && (!slice.prefs.date_from.is_empty() || !slice.prefs.date_to.is_empty());
    !slice.committed.trim().is_empty() || filter.favorites_only || !filter.kinds.is_empty() || dated
}

pub fn clear_filters(s: &mut State) {
    s.features.sessions.search = TextEdit::new(String::new());
    s.features.sessions.committed.clear();
    let view = s.features.sessions.prefs.view;
    *s.features.sessions.prefs.filter_mut() = prefs::Filter::default();
    prefs::save_filters(s);
    if view == View::Sessions {
        s.features.sessions.prefs.date_from.clear();
        s.features.sessions.prefs.date_to.clear();
        prefs::save_dates(s);
    }
    restart(s);
}

/// Whether the database may hold older visits than the ones shown.
pub fn has_more(s: &State) -> bool {
    let slice = &s.features.sessions;
    slice.sessions.len() >= slice.limit && slice.limit < LIMIT_MAX
}

pub fn load_more(s: &mut State) {
    if !has_more(s) || s.features.sessions.data == Load::Loading {
        return;
    }
    let slice = &mut s.features.sessions;
    slice.limit = (slice.limit + PAGE).min(LIMIT_MAX);
    reload(s);
}

pub fn is_open(s: &State, key: &str) -> bool {
    s.features.sessions.closed_by_default == s.features.sessions.toggled.contains(key)
}

pub fn toggle_session(s: &mut State, key: &str) {
    let slice = &mut s.features.sessions;
    if !slice.toggled.remove(key) {
        slice.toggled.insert(key.to_owned());
    }
    slice.revision += 1;
}

pub fn all_open(s: &State) -> bool {
    s.features.sessions.sessions.iter().all(|session| is_open(s, &model::session_key(session)))
}

pub fn expand_all(s: &mut State, open: bool) {
    let slice = &mut s.features.sessions;
    slice.closed_by_default = !open;
    slice.toggled.clear();
    slice.revision += 1;
}

/// Adds `key` to a set of open things, or takes it out.
pub fn flip(s: &mut State, set: fn(&mut super::Slice) -> &mut std::collections::HashSet<String>, key: &str) {
    let slice = &mut s.features.sessions;
    let set = set(slice);
    if !set.remove(key) {
        set.insert(key.to_owned());
    }
    slice.revision += 1;
}

/// Applies a change to the table's columns and keeps it.
pub fn change_layout(s: &mut State, edit: impl FnOnce(&mut super::layout::Layout)) {
    edit(&mut s.features.sessions.prefs.layout);
    prefs::save_layout(s);
}

pub fn set_sort(s: &mut State, column: super::layout::Col, descending: bool) {
    change_layout(s, |layout| layout.sort = (column, descending));
    let slice = &mut s.features.sessions;
    model::sort_rows(&mut slice.rows, column == super::layout::Col::Type, descending);
    slice.revision += 1;
}
