//! A person's profile, drawn in the dock and as a full page.
//!
//! Everything loaded for the person on screen lives in [`Slice`] and is thrown
//! away when another one is opened. `generation` is how a late answer is told
//! apart from a current one.

mod actions;
mod activity;
mod activity_view;
mod backdrop;
mod dialogs;
mod dialogs_moderation;
mod dialogs_report;
mod dialogs_social;
mod facts;
mod fetch;
mod head;
mod host;
mod lists;
mod load;
mod menu;
mod model;
mod moderation;
mod page;
mod prefs;
mod provider;
mod tab_details;
mod tab_history;
mod tab_info;
mod tab_lists;
mod tabs;
#[cfg(test)]
mod tests;

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::entitydialog::Kind;
use crate::state::State;

pub use model::Slice;

pub static FEATURE: Feature = Feature {
    detail,
    overlays,
    inspected,
    on_event,
    ..Feature::named("profile")
};

/// The person on screen, when the dock holds one.
fn shown(s: &State) -> Option<&str> {
    s.dialog
        .active
        .as_ref()
        .filter(|active| active.kind == Kind::User)
        .map(|active| active.entity_id.as_str())
}

fn detail(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> Option<El> {
    let id = shown(s)?;
    Some(page::build(s, k, layer, id, wide))
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if shown(s).is_some_and(|id| id == s.features.profile.id) {
        dialogs::build(s, k, layer);
    }
}

fn inspected(s: &mut State, tx: &mut Tx) {
    let Some(id) = shown(s).map(str::to_owned) else {
        return;
    };
    load::open(s, &id, tx);
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name == "realtimeFriendProjection" && shown(s).is_some_and(|id| id == s.features.profile.id) {
        load::roster_changed(s);
    }
}
