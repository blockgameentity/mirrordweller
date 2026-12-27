//! Profile backups: the automatic schedule, a backup now and the copy kept
//! aside after a restore.

use std::path::PathBuf;

use rune::Tx;
use serde_json::{Value, json};

use super::backup_auto::editable;
use super::common::{self, str_at, words};
use super::pick;
use crate::state::State;
use crate::ui::Confirm;

const EXTENSION: &str = "vrcx0backup";

#[derive(Debug, Clone, Default)]
pub(super) struct Backup {
    pub settings: Option<Value>,
    pub loading: bool,
    pub saving: bool,
    pub busy: bool,
    pub status: Value,
    revision: Option<u64>,
    notified: Option<u64>,
    /// `{count, cleanupAllowed}` of the data a restore kept aside.
    pub rollback: Option<Value>,
    pub clearing: bool,
}

fn data(s: &mut State) -> &mut Backup {
    &mut s.features.maintenance.backup
}

pub(super) fn load(s: &mut State) {
    load_settings(s);
    load_rollback(s);
    s.backend.blocking(
        "app__profile_backup_current_status",
        |host| common::json(Ok::<_, String>(host.profile_backup().current_status())),
        |s, result, _tx| match result {
            Ok(status) => apply_status(s, &status),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn load_settings(s: &mut State) {
    data(s).loading = true;
    s.backend.blocking(
        "app__profile_backup_get_settings",
        |host| common::json(Ok::<_, String>(host.profile_backup().settings())),
        |s, result, _tx| {
            data(s).loading = false;
            match result {
                Ok(settings) => data(s).settings = Some(settings),
                Err(_) => s.ui.toasts.error(words("profile_backup.settings_load_failed")),
            }
        },
    );
}

pub(super) fn load_rollback(s: &mut State) {
    s.backend.blocking(
        "app__profile_restore_rollback_state",
        |host| common::json(host.profile_backup().restore_rollback_state()),
        |s, result, _tx| data(s).rollback = result.ok(),
    );
}

/// The locale key of a backup error code.
pub(super) fn error_key(code: &str) -> &'static str {
    match code {
        "operationBusy" => "profile_backup.error.busy",
        "deliveryPending" => "profile_backup.error.delivery_pending",
        "pendingRestore" => "profile_backup.error.pending_restore",
        "pendingDataDirMigration" => "data_dir_migration.error.pendingMigration",
        "directoryUnavailable" => "profile_backup.error.directory_unavailable",
        "permissionDenied" => "profile_backup.error.permission_denied",
        "localDiskFull" => "profile_backup.error.local_disk_full",
        "targetDiskFull" => "profile_backup.error.target_disk_full",
        "deviceRemoved" => "profile_backup.error.device_removed",
        "alreadyExists" => "profile_backup.error.already_exists",
        "artifactMissing" => "profile_backup.error.backup_unavailable",
        "snapshotFailed" => "profile_backup.error.snapshot_failed",
        "packageFailed" => "profile_backup.error.package_failed",
        "io" => "profile_backup.error.io",
        _ => "profile_backup.error.unknown",
    }
}

/// What a running backup is doing.
pub(super) fn phase_key(status: &Value) -> &'static str {
    match str_at(status, "phase") {
        "deliver" if status["percent"].is_null() => "profile_backup.phase_finalize",
        "snapshot" => "profile_backup.phase_snapshot",
        "package" => "profile_backup.phase_package",
        "deliver" => "profile_backup.phase_deliver",
        _ if str_at(status, "kind") == "auto" => "profile_backup.automatic_running",
        _ => "profile_backup.manual_running",
    }
}

/// Takes a newer status, and says once how a finished backup went.
pub(super) fn apply_status(s: &mut State, status: &Value) {
    let Some(revision) = status["revision"].as_u64() else { return };
    let backup = data(s);
    if backup.revision.is_some_and(|seen| revision <= seen) {
        return;
    }
    backup.revision = Some(revision);
    backup.status = status.clone();
    let outcome = &status["lastOutcome"];
    let Some(finished) = outcome["revision"].as_u64() else { return };
    if backup.notified.is_some_and(|seen| finished <= seen) {
        return;
    }
    backup.notified = Some(finished);
    if outcome["succeeded"] == true {
        // The automatic run moved "last backup".
        if str_at(outcome, "kind") == "auto" && data(s).settings.is_some() {
            load_settings(s);
        }
        let file = str_at(outcome, "fileName");
        let saved = words("profile_backup.backup_saved");
        s.ui.toasts.success(if file.is_empty() { saved } else { crate::i18n::labelled(&saved, file) });
    } else {
        s.ui.toasts.error(words(error_key(str_at(outcome, "errorCode"))));
    }
}

/// Saves settings, restoring what was shown if the host refuses them.
pub(super) fn save(s: &mut State, settings: Value, picked: Option<PathBuf>) {
    let previous = data(s).settings.replace(settings.clone());
    data(s).saving = true;
    s.backend.blocking(
        "app__profile_backup_set_settings",
        move |host| {
            if let Some(path) = picked {
                host.register_host_file_access(path);
            }
            let settings = serde_json::from_value(settings).map_err(|error| error.to_string())?;
            common::json(host.profile_backup().set_settings(settings))
        },
        move |s, result, _tx| {
            data(s).saving = false;
            match result {
                Ok(saved) => data(s).settings = Some(saved),
                Err(_) => {
                    data(s).settings = previous;
                    s.ui.toasts.error(words("profile_backup.settings_save_failed"));
                }
            }
        },
    );
}

/// How many backups are kept counts the newest one; the setting counts the rest.
pub(super) fn kept(settings: &Value) -> u64 {
    settings["autoRetainExtra"].as_u64().unwrap_or(2) + 1
}

pub(super) fn step(s: &mut State, field: &'static str, by: i64) {
    let Some(mut settings) = editable(s) else { return };
    let (low, high) = if field == "autoIntervalDays" { (1, 30) } else { (1, 5) };
    let current = settings[field].as_i64().unwrap_or(low);
    let next = (current + by).clamp(low, high);
    if next != current {
        settings[field] = json!(next);
        save(s, settings, None);
    }
}

fn file_name(now: chrono::DateTime<chrono::Local>) -> String {
    format!("VRCX-0-backup-{}.{EXTENSION}", now.format("%Y%m%d-%H%M%S"))
}

pub(super) fn filter_label() -> String {
    words("profile_backup.file_filter")
}

pub(super) fn backup_now(s: &mut State, tx: &mut Tx) {
    let Some(settings) = editable(s) else { return };
    if data(s).busy {
        return;
    }
    let name = file_name(chrono::Local::now());
    let filter = filter_label();
    pick::save_file(
        tx,
        str_at(&settings, "autoTargetDir"),
        &name,
        (&filter, EXTENSION),
        |s, path, _tx| run(s, path),
    );
}

fn run(s: &mut State, path: PathBuf) {
    data(s).busy = true;
    s.backend.blocking(
        "app__profile_backup_run_manual",
        move |host| {
            host.register_host_file_access(&path);
            common::json(host.profile_backup().run_manual(path.to_string_lossy().into_owned()))
        },
        |s, result, _tx| {
            data(s).busy = false;
            match result {
                Ok(outcome) => accepted(s, &outcome),
                Err(_) => s.ui.toasts.error(words("profile_backup.backup_start_failed")),
            }
        },
    );
}

/// Shows the status a request answered with, and why it was refused.
fn accepted(s: &mut State, outcome: &Value) {
    apply_status(s, &outcome["status"]);
    if outcome["accepted"] != true {
        s.ui.toasts.error(words(error_key(str_at(&outcome["error"], "code"))));
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum StatusAction {
    Retry,
    Discard,
    Dismiss,
}

pub(super) fn status_action(s: &mut State, action: StatusAction) {
    if data(s).busy {
        return;
    }
    data(s).busy = true;
    let name = match action {
        StatusAction::Retry => "app__profile_backup_retry_delivery",
        StatusAction::Discard => "app__profile_backup_discard_pending",
        StatusAction::Dismiss => "app__profile_backup_dismiss_error",
    };
    s.backend.blocking(
        name,
        move |host| {
            let backups = host.profile_backup();
            match action {
                StatusAction::Retry => common::json(Ok::<_, String>(backups.retry_delivery())),
                StatusAction::Discard => common::json(Ok::<_, String>(backups.discard_pending())),
                StatusAction::Dismiss => common::json(Ok::<_, String>(backups.dismiss_error())),
            }
        },
        move |s, result, _tx| {
            data(s).busy = false;
            match result {
                Ok(status) if matches!(action, StatusAction::Dismiss) => apply_status(s, &status),
                Ok(outcome) => accepted(s, &outcome),
                Err(_) => s.ui.toasts.error(words("profile_backup.action_failed")),
            }
        },
    );
}

/// Discarding throws away a finished backup that was never saved.
pub(super) fn ask_discard(s: &mut State) {
    s.ui.confirm = Some(
        Confirm::new(
            words("profile_backup.discard_backup"),
            crate::i18n::t(
                "ui.maintenance.discard_backup",
                "The finished backup that could not be saved is deleted. Your profile is not changed.",
            ),
            words("profile_backup.discard_backup"),
            |s: &mut State, _tx| status_action(s, StatusAction::Discard),
        )
        .danger(),
    );
}

pub(super) fn ask_clear_rollback(s: &mut State) {
    s.ui.confirm = Some(
        Confirm::new(
            words("profile_backup.rollback_cleanup_confirm_title"),
            words("profile_backup.rollback_cleanup_confirm_description"),
            words("profile_backup.clear_rollback"),
            |s: &mut State, _tx| clear_rollback(s),
        )
        .danger(),
    );
}

fn clear_rollback(s: &mut State) {
    if data(s).clearing {
        return;
    }
    data(s).clearing = true;
    s.backend.blocking(
        "app__profile_restore_clear_rollback",
        |host| common::json(Ok::<_, String>(host.profile_backup().clear_restore_rollback())),
        |s, result, _tx| {
            data(s).clearing = false;
            let failed = |code: &str| {
                words(match code {
                    "operationBusy" => "profile_backup.rollback_error.busy",
                    "pendingRestore" => "profile_backup.rollback_error.protected",
                    "pendingDataDirMigration" => "data_dir_migration.error.pendingMigration",
                    _ => "profile_backup.rollback_error.io",
                })
            };
            match result {
                Ok(outcome) => {
                    data(s).rollback = Some(outcome["state"].clone());
                    if outcome["accepted"] == true {
                        s.features.maintenance.notices.remove(super::notice::ROLLBACK);
                        s.ui.toasts.success(words("profile_backup.rollback_cleanup_succeeded"));
                    } else {
                        s.ui.toasts.error(failed(str_at(&outcome["error"], "code")));
                    }
                }
                Err(_) => s.ui.toasts.error(failed("io")),
            }
        },
    );
}
