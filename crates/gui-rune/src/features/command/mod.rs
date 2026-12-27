//! Search everything (Ctrl K): friends, favourites, worlds, groups, avatars,
//! pages, settings, tools, actions and direct access, in one panel.
//!
//! It is open while `s.quick_search_open` is set.

mod catalog;
mod demo;
mod direct;
mod friends;
mod history;
mod instances;
mod matching;
mod model;
mod open;
mod perform;
mod remote;
mod results;
mod row;
mod tool;
mod view;

use std::sync::Arc;

use rune::{TextEdit, Tx};
use serde_json::Value;

use self::matching::Folded;
use self::model::{Group, Item};
use super::Feature;
use crate::backend::events::Event;
use crate::quicksearch::HistoryEntry;
use crate::state::State;

/// Written into the shell's copy of the query while this panel holds a session.
/// The shell clears it when it closes the panel, so the next opening starts
/// over whichever way the last one ended.
const LIVE: &str = "open";

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    query: TextEdit,
    selected: usize,
    /// The selection was moved since the text last changed, so keep it on the
    /// same row when late results arrive.
    moved: bool,
    groups: Vec<Group>,
    /// Pages, tools, settings and actions, folded once per opening.
    catalog: Arc<Vec<(catalog::Entry, Folded, Folded)>>,
    remote: remote::Remote,
    history: Vec<HistoryEntry>,
    /// Text on the clipboard that names something.
    clipboard: Option<(String, direct::Target)>,
    /// A code is being resolved with VRChat.
    opening: bool,
    /// Open group instances, from the runtime.
    /// Groups with an instance open now, one row each.
    instances: Vec<model::Item>,
}

impl Slice {
    fn items(&self) -> impl Iterator<Item = &Item> {
        self.groups.iter().flat_map(|group| &group.items)
    }

    fn count(&self) -> usize {
        self.items().count()
    }

    fn selected_item(&self) -> Option<&Item> {
        self.items().nth(self.selected)
    }
}

pub use demo::demo;
pub use perform::opened;

pub static FEATURE: Feature =
    Feature { overlays: view::overlays, on_event, ..Feature::named("command") };

/// Recomputes the rows, holding the selection on the same thing if the user put
/// it there.
fn refresh(s: &mut State) {
    let held = s.features.command.moved.then(|| {
        s.features.command.selected_item().map(|item| item.target.clone())
    });
    let groups = results::build(s);
    let slice = &mut s.features.command;
    slice.groups = groups;
    let at = held.flatten().and_then(|target| {
        slice.items().position(|item| item.target == target)
    });
    slice.selected = at.unwrap_or(0);
}

/// The text in the box changed.
fn typed(s: &mut State) {
    let slice = &mut s.features.command;
    slice.moved = false;
    slice.opening = false;
    slice.clipboard = None;
    remote::ask(s);
    refresh(s);
}

/// Starts a session: an empty box, fresh history and a look at the clipboard.
fn begin(s: &mut State, _tx: &mut Tx) {
    if s.quick_search.normalized == LIVE {
        return;
    }
    LIVE.clone_into(&mut s.quick_search.normalized);
    let catalog = catalog::build()
        .into_iter()
        .map(|entry| {
            let (name, words) = (Folded::new(&entry.item.name), Folded::new(&entry.words));
            (entry, name, words)
        })
        .collect();
    let slice = &mut s.features.command;
    slice.catalog = Arc::new(catalog);
    slice.query = TextEdit::default();
    slice.moved = false;
    slice.opening = false;
    slice.clipboard = None;
    // An answer left over from a session the shell ended.
    if !slice.remote.asked.is_empty() {
        slice.remote.clear();
    }
    history::load(s);
    read_clipboard(s);
    refresh(s);
}

fn read_clipboard(s: &State) {
    s.backend.blocking(
        "app__get_clipboard",
        |_| vrcx_0_host_desktop::clipboard::get_clipboard_text(),
        |s, result, _tx| {
            let Ok(text) = result else { return };
            // Typing has already said what is wanted.
            if !s.quick_search_open || !s.features.command.query.text.is_empty() {
                return;
            }
            let text = text.trim().to_owned();
            if let Some(found) = direct::parse(&text).filter(|found| found.sure) {
                s.features.command.clipboard = Some((text, found.target));
                refresh(s);
            }
        },
    );
}

/// Ends the session.
fn close(s: &mut State) {
    s.quick_search_open = false;
    s.quick_search.close();
    let slice = &mut s.features.command;
    slice.opening = false;
    slice.groups.clear();
    slice.remote.clear();
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name == "runtimeGroupInstancesProjection" {
        group_instances(s, &event.payload);
    }
    if !s.quick_search_open {
        return;
    }
    if !s.signed_in {
        close(s);
    } else if matches!(
        event.name.as_str(),
        "realtimeFriendProjection" | "socialBaselineProjection" | "runtimeGroupInstancesProjection"
    ) {
        // Rows move as friends do; the selection stays on its row.
        s.features.command.moved = true;
        refresh(s);
    }
}

fn group_instances(s: &mut State, payload: &Value) {
    let user = payload["userId"].as_str().unwrap_or_default().trim();
    if user.is_empty() {
        if payload["status"] == "idle" {
            s.features.command.instances.clear();
        }
    } else if user == s.store.me() {
        if let Some(list) = payload["instances"].as_array() {
            s.features.command.instances = instances::items(list, user);
        }
    }
}

#[cfg(test)]
mod tests;
