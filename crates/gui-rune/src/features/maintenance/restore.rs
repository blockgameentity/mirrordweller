//! Restoring a backup: check the file, ask, stage it and restart. Also how the
//! last restore went, told at startup.

use std::path::PathBuf;

use rune::Tx;
use serde_json::Value;

use super::common::{self, str_at, words};
use super::{backup, notice, pick};
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub(super) enum Flow {
    #[default]
    Closed,
    Validating,
    /// The `validation` the host answered with.
    Confirm(Value),
    Preparing,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Restore {
    pub flow: Flow,
    /// The newest progress of the running step.
    pub progress: Option<Value>,
    revision: u64,
    /// A restore that failed before this start.
    pub failed: Option<Value>,
}

fn data(s: &mut State) -> &mut Restore {
    &mut s.features.maintenance.restore
}

/// The locale key of why a restore was refused.
pub(super) fn failure_key(code: &str) -> &'static str {
    match code {
        "operationBusy" => "profile_backup.error.busy",
        "pendingRestore" => "profile_backup.error.pending_restore",
        "pendingDataDirMigration" => "data_dir_migration.error.pendingMigration",
        "invalidArchive" | "invalidEntries" | "invalidAppVersion" => {
            "profile_backup.error.invalid_archive"
        }
        "unsupportedManifestVersion" => "profile_backup.error.unsupported_manifest",
        "newerAppVersion" => "profile_backup.error.newer_app_version",
        "newerDatabaseVersion" => "profile_backup.error.newer_database_version",
        "contentSizeMismatch" | "contentHashMismatch" => "profile_backup.error.checksum_mismatch",
        "validationExpired" => "profile_backup.error.validation_expired",
        "databaseCheckFailed" | "databaseVersionMismatch" => {
            "profile_backup.error.database_corrupt"
        }
        "notProfileDatabase" => "profile_backup.error.not_vrcx0_profile",
        "stagingCorrupted" => "profile_backup.restore_failure.staging_corrupted",
        "databaseOpenFailed" => "profile_backup.restore_failure.db_open_failed",
        "io" => "profile_backup.error.io",
        _ => "profile_backup.error.unknown",
    }
}

pub(super) fn choose(s: &mut State, tx: &mut Tx) {
    if !matches!(data(s).flow, Flow::Closed) {
        return;
    }
    let start = s
        .features
        .maintenance
        .backup
        .settings
        .as_ref()
        .map_or("", |settings| str_at(settings, "autoTargetDir"))
        .to_owned();
    let filter = backup::filter_label();
    pick::open_file(tx, &start, (&filter, "vrcx0backup"), |s, path, _tx| validate(s, path));
}

fn validate(s: &mut State, path: PathBuf) {
    let restore = data(s);
    restore.flow = Flow::Validating;
    restore.progress = None;
    s.backend.blocking(
        "app__profile_restore_validate",
        move |host| {
            host.register_host_file_access(&path);
            common::json(host.profile_backup().validate_restore(path.to_string_lossy().into_owned()))
        },
        |s, result, _tx| validated(s, result),
    );
}

pub(super) fn validated(s: &mut State, result: Result<Value, String>) {
    data(s).flow = Flow::Closed;
    match result {
        Ok(outcome) if !outcome["validation"].is_null() => {
            data(s).flow = Flow::Confirm(outcome["validation"].clone());
        }
        Ok(outcome) => {
            s.ui.toasts.error(words(failure_key(str_at(&outcome["failure"], "code"))));
        }
        Err(_) => s.ui.toasts.error(words("profile_backup.restore_validation_failed")),
    }
}

/// Restores the checked backup over the current profile, then restarts.
pub(super) fn confirm(s: &mut State, _tx: &mut Tx) {
    let Flow::Confirm(validation) = &data(s).flow else { return };
    let sha = str_at(validation, "stagedSha256").to_owned();
    let restore = data(s);
    restore.flow = Flow::Preparing;
    restore.progress = None;
    s.backend.blocking(
        "app__profile_restore_request",
        move |host| {
            let request = host.profile_backup().request_restore(sha);
            common::json(Ok::<_, String>(request.outcome))
        },
        |s, result, tx| match result {
            Ok(outcome) if !outcome["validation"].is_null() => {
                crate::features::login::restart_after_task(s, tx);
            }
            Ok(outcome) => {
                data(s).flow = Flow::Closed;
                s.ui.toasts.error(words(failure_key(str_at(&outcome["failure"], "code"))));
            }
            Err(_) => {
                data(s).flow = Flow::Closed;
                s.ui.toasts.error(words("profile_backup.restore_request_failed"));
            }
        },
    );
}

/// Cancels at the question, throwing the staged copy away.
pub(super) fn cancel(s: &mut State) {
    if !matches!(data(s).flow, Flow::Confirm(_)) {
        return;
    }
    data(s).flow = Flow::Closed;
    s.backend.blocking(
        "app__profile_restore_discard_staged",
        |host| host.profile_backup().discard_staged_restore(),
        |s, result, _tx| {
            if result.is_err() {
                s.ui.toasts.error(words("profile_backup.error.io"));
            }
        },
    );
}

pub(super) fn progress(s: &mut State, progress: &Value) {
    let restore = data(s);
    let wanted = match restore.flow {
        Flow::Validating => "validate",
        Flow::Preparing => "prepare",
        _ => return,
    };
    let revision = progress["revision"].as_u64().unwrap_or(0);
    if str_at(progress, "operation") != wanted || revision <= restore.revision {
        return;
    }
    restore.revision = revision;
    restore.progress = Some(progress.clone());
}

pub(super) fn phase_key(progress: &Value) -> &'static str {
    match str_at(progress, "phase") {
        "copyArchive" => "profile_backup.restore_progress_copy",
        "extractDatabase" => "profile_backup.restore_progress_extract",
        "checkDatabase" => "profile_backup.restore_progress_database_check",
        _ => "profile_backup.restore_progress_verify_staging",
    }
}

/// Reads, once, how a restore that ran before this start ended.
pub(super) fn take_result(s: &mut State) {
    s.backend.blocking(
        "app__profile_restore_take_last_result",
        |host| {
            let backups = host.profile_backup();
            let result = backups.take_last_restore_result().map_err(|error| error.to_string())?;
            let kept = backups.restore_rollback_state().ok();
            common::json(Ok::<_, String>((result, kept)))
        },
        |s, result, _tx| match result {
            Ok(answer) => restored(s, &answer[0], &answer[1]),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn restored(s: &mut State, result: &Value, kept: &Value) {
    match str_at(result, "status") {
        "succeeded" => {
            if kept["count"].as_u64().unwrap_or(0) > 0 && kept["cleanupAllowed"] == true {
                s.features.maintenance.notices.rollback();
            } else {
                let done = words("profile_backup.restore_succeeded");
                let file = str_at(result, "sourceFileName");
                s.ui.toasts.success(if file.is_empty() { done } else { crate::i18n::labelled(&done, file) });
            }
        }
        "failed" => data(s).failed = Some(result.clone()),
        _ => {}
    }
}

pub(super) fn open_backup(s: &mut State) {
    s.features.maintenance.notices.remove(notice::ROLLBACK);
    s.ui.open = Some("maintenance:profile-backup".into());
}
