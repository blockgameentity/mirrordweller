//! Automatic backups: turning them on and off and choosing where they go.

use rune::Tx;
use serde_json::{Value, json};

use super::backup::save;
use super::common::str_at;
use super::pick;
use crate::state::State;

/// The settings, unless they are unknown or being saved.
pub(super) fn editable(s: &State) -> Option<Value> {
    let backup = &s.features.maintenance.backup;
    (!backup.saving && str_at(&backup.status, "state") != "running")
        .then(|| backup.settings.clone())
        .flatten()
}

pub(super) fn set_auto(s: &mut State, on: bool, tx: &mut Tx) {
    let Some(mut settings) = editable(s) else { return };
    settings["autoEnabled"] = json!(on);
    if on && str_at(&settings, "autoTargetDir").is_empty() {
        pick::open_folder(tx, "", move |s, path, _tx| {
            settings["autoTargetDir"] = json!(path.to_string_lossy());
            save(s, settings, Some(path));
        });
    } else {
        save(s, settings, None);
    }
}

pub(super) fn choose_folder(s: &mut State, tx: &mut Tx) {
    let Some(mut settings) = editable(s) else { return };
    let start = str_at(&settings, "autoTargetDir").to_owned();
    pick::open_folder(tx, &start, move |s, path, _tx| {
        settings["autoTargetDir"] = json!(path.to_string_lossy());
        save(s, settings, Some(path));
    });
}

