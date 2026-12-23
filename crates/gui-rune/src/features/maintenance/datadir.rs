//! Moving the data folder, what the last move left behind, and clearing the
//! old copy.

use std::path::PathBuf;

use rune::Tx;
use serde_json::{Value, json};

use super::common::{self, str_at, words, with};
use super::{notice, pick};
use crate::state::State;
use crate::ui::Confirm;

const REPROMPT_DAYS: i64 = 3;

#[derive(Debug, Clone, Default)]
pub(super) struct DataDir {
    /// `AppDataDirState` as the host answers it.
    pub state: Option<Value>,
    /// Where the data would go, once a folder was chosen.
    pub plan: Option<Value>,
    /// The chosen way to move: `migrate`, `adoptExisting` or `freshStart`.
    pub mode: &'static str,
    pub status: Value,
    revision: u64,
    pub submitting: bool,
}

fn data(s: &mut State) -> &mut DataDir {
    &mut s.features.maintenance.dir
}

/// Whether the folder is being copied, when the dialog may not close.
pub(super) fn running(dir: &DataDir) -> bool {
    dir.submitting || matches!(str_at(&dir.status, "state"), "running" | "cancelling")
}

pub(super) fn load(s: &mut State) {
    if !running(data(s)) {
        data(s).plan = None;
    }
    load_state(s);
}

fn load_state(s: &mut State) {
    s.backend.blocking(
        "appGetAppDataDirState",
        |host| common::json(host.data_dir().state()),
        |s, result, _tx| match result {
            Ok(state) => {
                apply_status(s, &state["migrationStatus"]);
                data(s).state = Some(state);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub(super) fn apply_status(s: &mut State, status: &Value) {
    let Some(revision) = status["revision"].as_u64() else { return };
    let dir = data(s);
    if revision < dir.revision {
        return;
    }
    let finished = str_at(&dir.status, "state") != str_at(status, "state")
        && matches!(str_at(status, "state"), "completed" | "cancelled" | "error");
    dir.revision = revision;
    dir.status = status.clone();
    if finished {
        if str_at(status, "state") == "error" {
            let code = str_at(&status["error"], "code");
            s.ui.toasts.error(words(&error_key(code)));
        }
        load_state(s);
    }
}

pub(super) fn error_key(code: &str) -> String {
    let code = if code.is_empty() { "io" } else { code };
    format!("data_dir_migration.error.{code}")
}

pub(super) fn display_path(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    }
}

/// Refuses while the folder is forced from the command line.
fn movable(s: &mut State) -> Option<Value> {
    let state = data(s).state.clone()?;
    if state["cliOverride"] == true {
        s.ui.toasts
            .error(words("view.settings.advanced.advanced.data_directory.cli_override"));
        return None;
    }
    Some(state)
}

pub(super) fn choose(s: &mut State, tx: &mut Tx) {
    let Some(state) = movable(s) else { return };
    let start = ["persistedDir", "currentDir", "defaultDir"]
        .iter()
        .map(|key| str_at(&state, key))
        .find(|path| !path.is_empty())
        .unwrap_or_default()
        .to_owned();
    pick::open_folder(tx, &start, |s, path, _tx| plan(s, path.to_string_lossy().into_owned(), Some(path)));
}

pub(super) fn restore_default(s: &mut State, _tx: &mut Tx) {
    let Some(state) = movable(s) else { return };
    plan(s, str_at(&state, "defaultDir").to_owned(), None);
}

fn plan(s: &mut State, path: String, picked: Option<PathBuf>) {
    s.backend.blocking(
        "appPlanDataDirMigration",
        move |host| {
            if let Some(picked) = picked {
                host.register_host_file_access(picked);
            }
            common::json(host.data_dir().plan(path))
        },
        |s, result, _tx| match result {
            Ok(plan) => {
                let dir = data(s);
                dir.mode = "migrate";
                dir.plan = Some(plan);
                if str_at(&dir.status, "state") != "running" {
                    dir.status = json!({});
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// The two ways to use the chosen folder.
pub(super) fn modes(plan: &Value) -> [&'static str; 2] {
    if str_at(plan, "targetState") == "existingProfile" {
        ["migrate", "adoptExisting"]
    } else {
        ["migrate", "freshStart"]
    }
}

pub(super) fn too_small(plan: &Value) -> bool {
    plan["availableBytes"].as_u64().unwrap_or(0) < plan["requiredBytes"].as_u64().unwrap_or(0)
}

pub(super) fn start(s: &mut State, _tx: &mut Tx) {
    let dir = data(s);
    let Some(plan) = dir.plan.clone() else { return };
    let mode = dir.mode;
    if running(dir) || (mode == "migrate" && too_small(&plan)) {
        return;
    }
    dir.submitting = true;
    let path = str_at(&plan, "targetPath").to_owned();
    s.backend.blocking(
        "appRequestDataDirMigration",
        move |host| {
            let mode = serde_json::from_value(json!(mode)).map_err(|error| error.to_string())?;
            common::json(host.data_dir().request_migration(path, mode))
        },
        |s, result, _tx| {
            data(s).submitting = false;
            match result {
                Ok(outcome) => answered(s, &outcome),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn answered(s: &mut State, outcome: &Value) {
    apply_status(s, &outcome["status"]);
    if outcome["accepted"] != true {
        s.ui.toasts.error(words(&error_key(str_at(&outcome["error"], "code"))));
    }
}

pub(super) fn cancel(s: &mut State, _tx: &mut Tx) {
    s.backend.blocking(
        "appCancelDataDirMigration",
        |host| common::json(Ok::<_, String>(host.data_dir().request_cancel())),
        |s, result, _tx| match result {
            Ok(outcome) => answered(s, &outcome),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub(super) fn ask_cleanup(s: &mut State, old: &str, bytes: u64) {
    let detail = with(
        "data_dir_migration.cleanup.confirm_description",
        &[("path", &display_path(old)), ("size", &common::bytes(bytes))],
    );
    s.ui.confirm = Some(
        Confirm::new(
            words("data_dir_migration.cleanup.confirm_title"),
            detail,
            words("data_dir_migration.cleanup.action"),
            |s: &mut State, _tx| cleanup(s),
        )
        .danger(),
    );
}

fn cleanup(s: &mut State) {
    s.backend.blocking(
        "appCleanupMigratedDataDir",
        |host| common::json(host.data_dir().cleanup_migrated_data()),
        |s, result, _tx| match result {
            Ok(report) => {
                s.features.maintenance.notices.remove(notice::CLEANUP);
                load_state(s);
                if report.is_null() {
                    return;
                }
                let size = common::bytes(report["freedBytes"].as_u64().unwrap_or(0));
                let skipped = report["skipped"].as_array().map_or(0, Vec::len).to_string();
                let key = if skipped == "0" {
                    "data_dir_migration.cleanup.freed"
                } else {
                    "data_dir_migration.cleanup.completed_with_skipped"
                };
                s.ui.toasts.success(format!(
                    "{}. {}",
                    words("data_dir_migration.cleanup.completed"),
                    with(key, &[("size", &size), ("count", &skipped)])
                ));
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub(super) fn dismiss_cleanup(s: &mut State, _tx: &mut Tx) {
    s.backend.blocking(
        "appDismissDataDirCleanup",
        |host| host.data_dir().dismiss_cleanup(),
        |s, result, _tx| match result {
            Ok(()) => {
                s.features.maintenance.notices.remove(notice::CLEANUP);
                s.ui.toasts.success(words("data_dir_migration.cleanup.dismissed"));
                load_state(s);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// How the move that ran before this start went, and the old copy's reminder.
pub(super) fn check_startup(s: &mut State) {
    s.backend.blocking(
        "appTakeDataDirMigrationResult",
        |host| {
            let state = host.data_dir().state().map_err(|error| error.to_string())?;
            let result = host.data_dir().take_last_result().unwrap_or_else(|error| {
                tracing::warn!(%error, "could not read the data folder move's result");
                None
            });
            common::json(Ok::<_, String>((result, state)))
        },
        |s, result, _tx| match result {
            Ok(answer) => {
                report(s, &answer[0]);
                remind(s, &answer[1]["cleanupPending"], chrono::Utc::now());
            }
            Err(error) => tracing::warn!(%error, "could not check the data folder"),
        },
    );
}

fn report(s: &mut State, result: &Value) {
    match str_at(result, "status") {
        "databaseOpenFailed" => s.ui.toasts.error(format!(
            "{}. {}",
            words("data_dir_migration.result.failed_title"),
            words("data_dir_migration.result.database_open_failed")
        )),
        "interrupted" => s.ui.toasts.info(words("data_dir_migration.result.interrupted")),
        "succeeded" => {
            let mut said = words("data_dir_migration.result.succeeded");
            for warning in result["warnings"].as_array().into_iter().flatten() {
                let key = warning.as_str().unwrap_or_default();
                said = format!("{said}. {}", words(&format!("data_dir_migration.warning.{key}")));
            }
            s.ui.toasts.success(said);
        }
        _ => {}
    }
}

/// Offers the cleanup, at most every few days and never once dismissed.
pub(super) fn remind(s: &mut State, pending: &Value, now: chrono::DateTime<chrono::Utc>) {
    if pending.is_null() || pending["dismissed"] == true {
        return;
    }
    let recent = chrono::DateTime::parse_from_rfc3339(str_at(pending, "lastPromptedAt"))
        .is_ok_and(|at| now.signed_duration_since(at) < chrono::Duration::days(REPROMPT_DAYS));
    if recent {
        return;
    }
    s.features.maintenance.notices.show(notice::Notice::Cleanup {
        old: str_at(pending, "oldDir").to_owned(),
        bytes: pending["bytes"].as_u64().unwrap_or(0),
    });
    let stamp = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    s.backend.blocking(
        "appMarkDataDirCleanupPrompted",
        move |host| host.data_dir().mark_cleanup_prompted(stamp),
        |_s, result, _tx| {
            if let Err(error) = result {
                tracing::warn!(%error, "could not record the cleanup reminder");
            }
        },
    );
}
