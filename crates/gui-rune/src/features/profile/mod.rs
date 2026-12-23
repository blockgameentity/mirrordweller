//! A person's profile, drawn in the dock and as a full page.
//!
//! Everything loaded for the person on screen lives in [`Slice`] and is thrown
//! away when another one is opened. `generation` is how a late answer is told
//! apart from a current one.

mod actions;
mod activity;
mod activity_view;
mod backdrop;
mod cleanup;
mod contrast;
mod demo;
mod dialogs;
mod dialogs_moderation;
mod dialogs_report;
mod dialogs_social;
mod facts;
mod fetch;
mod head;
mod host;
mod demo_pictures;
mod links;
mod keep;
mod lists;
mod load;
mod menu;
mod model;
mod moderation;
mod page;
mod pictures;
mod prefs;
mod provider;
mod tab_details;
mod tab_history;
mod tab_info;
mod tab_lists;
mod tab_mutual;
mod tabs;
mod strip;
mod whereabouts;
#[cfg(test)]
mod tests;

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::entitydialog::Kind;
use crate::state::State;

pub use cleanup::{plain_symbols, printable};
pub use demo::demo;
pub use model::Slice;

/// Reads the head of `id`'s profile before it is opened.
pub fn ahead(s: &mut State, id: &str) {
    keep::ahead(s, id);
}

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
    // Heard even while closed: opening yourself again does not ask anew.
    if event.name == "realtimeCurrentUserProjection" {
        load::own_user_changed(s, &event.payload["patch"]);
    }
    if s.features.profile.id.is_empty() || shown(s) != Some(s.features.profile.id.as_str()) {
        return;
    }
    match event.name.as_str() {
        "realtimeFriendProjection" => load::roster_changed(s),
        "realtimeFeedProjection" | "realtimeEntryCorrection" => {
            load::history_moved(s, &event.payload);
        }
        _ => {}
    }
}
