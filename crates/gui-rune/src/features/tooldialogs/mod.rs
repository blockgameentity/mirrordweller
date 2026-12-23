//! The dialog tools of the catalog: app launcher, list and note exports, LLM
//! endpoints, offline record, presence automation and purchase history.
//!
//! A dialog is open while `s.ui.open` is `tool:<catalog key>`.

use rune::{El, Tx, el};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::State;

pub mod demo;
mod demo_more;
mod demo_states;
mod export;
mod export_model;
mod frame;
mod launcher;
mod launcher_list;
mod launcher_model;
mod launcher_view;
mod llm;
mod llm_list;
mod llm_model;
mod llm_view;
mod notes;
mod notes_picture;
mod notes_view;
mod presence;
mod presence_context;
mod presence_friends;
mod presence_model;
mod presence_options;
mod presence_parts;
mod presence_time;
mod presence_view;
mod purchases;
mod purchases_model;
mod purchases_view;
mod record;
mod record_actions;
mod record_login;
mod record_model;
mod record_status;
mod record_view;
mod reply;
mod reply_view;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The dialog whose data was asked for, so it is asked once per opening.
    loaded: Option<&'static str>,
    /// The select open inside a dialog. `s.ui.open` holds the dialog itself.
    menu: Option<String>,
    export: export::Export,
    launcher: launcher::Launcher,
    llm: llm::Llm,
    notes: notes::Notes,
    record: record::Record,
    purchases: purchases::History,
    presence: presence::Presence,
    options: presence_options::Options,
    reply: reply::Reply,
}

pub static FEATURE: Feature = Feature {
    overlays,
    on_event,
    ..Feature::named("tooldialogs")
};

const PREFIX: &str = "tool:";

/// The catalog keys drawn here.
const OWN: [&str; 11] = [
    "app-launcher",
    "llm-endpoints",
    "offline-record",
    "presence-schedule",
    "presence-room-rules",
    "presence-invite-requests",
    "discord-names",
    "export-notes",
    "export-friend-list",
    "export-own-avatars",
    "purchase-history",
];

/// Catalog dialogs other features draw under their own names.
const ELSEWHERE: [&str; 5] = [
    "edit-invite-message",
    "profile-backup",
    "registry-backup",
    "vrchat-config",
    "launch-options",
];

fn own(key: &str) -> Option<&'static str> {
    let key = crate::toolscatalog::normalize_pinned_tool_key(key);
    OWN.iter().find(|own| **own == key).copied()
}

/// Opens the dialog of the catalog tool `key` and loads what it shows.
pub fn open(s: &mut State, key: &str, tx: &mut Tx) {
    if let Some(key) = own(key) {
        s.ui.open = Some(format!("{PREFIX}{key}"));
        s.features.tooldialogs.loaded = None;
        load(s, key);
        return;
    }
    match key {
        "edit-invite-message" => {
            s.ui.open = None;
            super::invites::edit_messages(s, tx);
        }
        "profile-backup" | "registry-backup" | "vrchat-config" | "launch-options" => {
            super::maintenance::open(s, key, tx);
        }
        _ => s.ui.open = Some(format!("{PREFIX}{key}")),
    }
}

/// Loads a dialog's data, unless this opening already did.
fn load(s: &mut State, key: &'static str) {
    if s.features.tooldialogs.loaded == Some(key) {
        return;
    }
    if let Some(previous) = s.features.tooldialogs.loaded {
        unload(s, previous);
    }
    s.features.tooldialogs.loaded = Some(key);
    s.features.tooldialogs.menu = None;
    match key {
        "app-launcher" => launcher::load(s),
        "llm-endpoints" => llm::load(s),
        "discord-names" => export::load_discord(s),
        "export-notes" => notes::load(s),
        "offline-record" => record::load(s),
        "export-friend-list" => export::load_friends(s),
        "export-own-avatars" => export::load_avatars(s),
        "purchase-history" => purchases::load(s),
        "presence-invite-requests" => {
            reply::load(s);
            presence_options::load(s);
        }
        "presence-schedule" => presence::load(s, true),
        "presence-room-rules" => {
            presence::load(s, false);
            presence_options::load(s);
        }
        _ => {}
    }
}

/// What leaving a dialog ends.
fn unload(s: &mut State, key: &str) {
    if key == "app-launcher" {
        launcher::commit(s);
    }
    if key == "export-notes" {
        notes::leave(s);
    }
    s.features.tooldialogs.loaded = None;
    s.features.tooldialogs.menu = None;
}

fn close(s: &mut State) {
    s.ui.open = None;
    if let Some(key) = s.features.tooldialogs.loaded {
        unload(s, key);
    }
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(key) = s.ui.open.as_deref().and_then(|open| open.strip_prefix(PREFIX)) else {
        return;
    };
    if let Some(elsewhere) = ELSEWHERE.iter().find(|other| **other == key).copied() {
        // Opened by the bare string: hand it to whoever draws it.
        layer.push(
            el().key(format!("tool-redirect:{elsewhere}"))
                .size(1.0, 1.0)
                .on_visible(move |s: &mut State, on, tx| {
                    if on {
                        open(s, elsewhere, tx);
                    }
                }),
        );
        return;
    }
    match own(key) {
        Some("app-launcher") => launcher_view::dialog(s, k, layer),
        Some("llm-endpoints") => llm_view::dialog(s, k, layer),
        Some("discord-names") => export::discord_dialog(s, k, layer),
        Some("export-notes") => notes_view::dialog(s, k, layer),
        Some("offline-record") => record_view::dialog(s, k, layer),
        Some("export-friend-list") => export::friends_dialog(s, k, layer),
        Some("export-own-avatars") => export::avatars_dialog(s, k, layer),
        Some("purchase-history") => purchases_view::dialog(s, k, layer),
        Some("presence-invite-requests") => reply_view::dialog(s, k, layer),
        Some("presence-schedule" | "presence-room-rules") => presence_view::dialog(s, k, layer),
        _ => {}
    }
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name == "appLauncherSnapshot" {
        launcher::on_snapshot(s, &event.payload);
    } else if event.name == "feedLoggerHealth" {
        record::on_health(s, &event.payload);
    } else if event.name == "feedLoggerSync" {
        record::on_sync(s, &event.payload);
    } else if event.name == "noteExportStatus" {
        notes::on_status(s, &event.payload);
    }
}

#[cfg(test)]
mod tests;
