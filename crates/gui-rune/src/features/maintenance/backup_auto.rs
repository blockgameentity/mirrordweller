//! Automatic backups: turning them on and off and choosing where they go.

use rune::Tx;
use serde_json::{Value, json};

use super::backup::save;
use super::common::{self, str_at, words};
use super::pick;
use crate::state::State;
use crate::ui::Confirm;

/// The settings, unless they are unknown or being saved.
pub(super) fn editable(s: &State) -> Option<Value> {
    let backup = &s.features.maintenance.backup;
    (!backup.saving && str_at(&backup.status, "state") != "running")
        .then(|| backup.settings.clone())
        .flatten()
}

pub(super) fn set_auto(s: &mut State, on: bool, tx: &mut Tx) {
    let Some(mut settings) = editable(s) else { return };
    if !on {
        recorder_check(s);
        return;
    }
    settings["autoEnabled"] = json!(true);
    if str_at(&settings, "autoTargetDir").is_empty() {
        pick::open_folder(tx, "", move |s, path, _tx| {
            settings["autoTargetDir"] = json!(path.to_string_lossy());
            save(s, settings, Some(path));
        });
    } else {
        save(s, settings, None);
    }
}

fn turn_off(s: &mut State) {
    if let Some(mut settings) = editable(s) {
        settings["autoEnabled"] = json!(false);
        save(s, settings, None);
    }
}

/// A self-hosted recorder relies on these backups, so it must go first.
fn recorder_check(s: &mut State) {
    s.backend.blocking(
        "app__feed_logger_settings_get",
        |host| common::json(host.feed_logger().settings_view()),
        |s, result, _tx| match result {
            Ok(view) if str_at(&view, "address").is_empty() => turn_off(s),
            Ok(_) => {
                s.ui.confirm = Some(
                    Confirm::new(
                        words("offline_record.backup_off_confirm_title"),
                        words("offline_record.backup_off_confirm_description"),
                        words("offline_record.backup_off_confirm"),
                        |s: &mut State, _tx| sync_recorder(s),
                    )
                    .danger(),
                );
            }
            Err(_) => s.ui.toasts.error(words("offline_record.action_failed")),
        },
    );
}

fn ask_continue(s: &mut State, failure: &str, next: fn(&mut State)) {
    s.ui.confirm = Some(
        Confirm::new(
            words(&format!("offline_record.{failure}_failed_title")),
            words(&format!("offline_record.{failure}_failed_description")),
            words("offline_record.continue_anyway"),
            move |s: &mut State, _tx| next(s),
        )
        .danger(),
    );
}

fn sync_recorder(s: &mut State) {
    s.backend.call(
        "app__feed_logger_sync",
        |host| async move { host.feed_logger().sync_now().await.map(drop) },
        |s, result, _tx| match result {
            Ok(()) => unpair_recorder(s),
            Err(_) => ask_continue(s, "sync", unpair_recorder),
        },
    );
}

fn unpair_recorder(s: &mut State) {
    s.backend.call(
        "app__feed_logger_unpair",
        |host| async move { host.feed_logger().unpair().await },
        |s, result, _tx| match result {
            Ok(()) => forget_recorder(s),
            Err(_) => ask_continue(s, "sign_out", forget_recorder),
        },
    );
}

fn forget_recorder(s: &mut State) {
    s.backend.blocking(
        "app__feed_logger_settings_clear",
        |host| host.feed_logger().clear_settings(),
        |s, result, _tx| match result {
            Ok(()) => turn_off(s),
            Err(_) => s.ui.toasts.error(words("offline_record.action_failed")),
        },
    );
}

pub(super) fn choose_folder(s: &mut State, tx: &mut Tx) {
    let Some(mut settings) = editable(s) else { return };
    let start = str_at(&settings, "autoTargetDir").to_owned();
    pick::open_folder(tx, &start, move |s, path, _tx| {
        settings["autoTargetDir"] = json!(path.to_string_lossy());
        save(s, settings, Some(path));
    });
}

