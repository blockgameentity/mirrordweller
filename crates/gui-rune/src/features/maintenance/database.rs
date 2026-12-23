//! The database upgrade that has to finish before the data is used, the import
//! from VRCX offered with it, and the ways out when it fails.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rune::Tx;
use serde_json::{Value, json};
use vrcx_0_runtime_host_desktop::{
    DatabaseUpgradeLifecycle, LegacyMigrationLifecycle, LegacyMigrationRequestMode,
};

use super::changelog_model::Version;
use super::common::{self, str_at, words};
use super::updater::RELEASES_PAGE;
use super::upgrade_timing::{self, Timing};
use super::{gate, sqlite};
use crate::state::State;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) enum Phase {
    #[default]
    Idle,
    /// Running; `true` when the dialog is worth showing.
    Running(bool),
    AskLegacy,
    LegacyRunning,
    Restarting,
    /// What the failed upgrade left behind.
    Failed(Value),
    NewerSchema(i64, i64),
}

#[derive(Debug, Clone, Default)]
pub(super) struct Database {
    pub phase: Phase,
    pub stage: String,
    pub done: u64,
    pub total: u64,
    pub log_path: String,
    pub busy: bool,
    pub timing: Timing,
}

fn data(s: &mut State) -> &mut Database {
    &mut s.features.maintenance.database
}

/// Whether the app must not be closed now.
pub(super) fn critical(database: &Database) -> bool {
    matches!(database.phase, Phase::Running(true) | Phase::Restarting)
}

#[derive(Default)]
struct Lifecycle {
    restart: AtomicBool,
}

// The restart itself stops the services, so only the request is noted.
impl DatabaseUpgradeLifecycle for Lifecycle {
    fn stop_runtime_services(&self) {}

    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }
}

impl LegacyMigrationLifecycle for Lifecycle {
    fn stop_runtime_services(&self) {}

    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }
}

pub(super) fn check(s: &mut State) {
    // The dialog asks again while it shows; only an idle database is checked.
    if data(s).phase != Phase::Idle {
        return;
    }
    s.backend.call(
        "app__database_upgrade_preflight",
        |host| async move {
            let preflight = common::json(host.database_upgrade().preflight().await)?;
            let legacy = common::json(Ok::<_, String>(host.legacy_migration().status()))?;
            Ok::<_, String>(json!({ "preflight": preflight, "legacy": legacy }))
        },
        |s, result, tx| match result {
            Ok(found) => preflighted(s, &found["preflight"], &found["legacy"], tx),
            Err(error) => failed(s, json!({ "reason": error }), tx),
        },
    );
}

pub(super) fn preflighted(s: &mut State, preflight: &Value, legacy: &Value, tx: &mut Tx) {
    match str_at(preflight, "status") {
        "blocked" => failed(s, preflight["failedUpgrade"].clone(), tx),
        "newerSchema" => newer(s, preflight, tx),
        "finished" => finished(s, &preflight["result"], tx),
        status => {
            let show = status != "current" || preflight["repairPending"] == true;
            if legacy["available"] == true {
                data(s).phase = Phase::AskLegacy;
                return;
            }
            let reason = str_at(legacy, "reason");
            if legacy["detected"] == true && !reason.is_empty() {
                s.ui.toasts.error(format!(
                    "{} {reason}",
                    words("message.database.migration_found_title")
                ));
            }
            run(s, show, false);
        }
    }
}

pub(super) fn run(s: &mut State, show: bool, retry: bool) {
    let database = data(s);
    database.phase = Phase::Running(show);
    database.stage = "preflight".into();
    database.done = 0;
    database.total = 0;
    upgrade_timing::started(s, show);
    if show {
        poll(s);
    }
    let command = if retry {
        "app__database_upgrade_retry"
    } else {
        "app__database_upgrade_run"
    };
    s.backend.call(
        command,
        move |host| async move {
            let upgrade = host.database_upgrade();
            if retry {
                common::json(upgrade.retry().await)
            } else {
                common::json(upgrade.run().await)
            }
        },
        |s, result, tx| match result {
            Ok(outcome) => upgrade_timing::settle(s, outcome, tx),
            Err(error) => failed(s, json!({ "reason": error }), tx),
        },
    );
}

fn poll(s: &mut State) {
    s.backend.call(
        "app__database_upgrade_progress",
        |host| async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            common::json(Ok::<_, String>(host.database_upgrade().progress()))
        },
        |s, result, _tx| {
            if !matches!(data(s).phase, Phase::Running(_)) {
                return;
            }
            if let Ok(progress) = result {
                let database = data(s);
                database.stage = str_at(&progress, "stage").to_owned();
                database.done = progress["completedUnits"].as_u64().unwrap_or(0);
                database.total = progress["totalUnits"].as_u64().unwrap_or(0);
            }
            poll(s);
        },
    );
}

pub(super) fn finished(s: &mut State, outcome: &Value, tx: &mut Tx) {
    match str_at(outcome, "status") {
        "current" | "upgraded" => {
            data(s).phase = Phase::Idle;
            let warning = str_at(outcome, "repairWarning");
            if !warning.is_empty() {
                s.ui.toasts.info(warning.to_owned());
            }
            gate::usable(s, tx);
        }
        "newerSchema" => newer(s, outcome, tx),
        _ => {
            let mut left = outcome["failedUpgrade"].clone();
            if left.is_null() {
                left = json!({ "reason": str_at(outcome, "error"), "noFreshStart": true });
            }
            failed(s, left, tx);
        }
    }
}

fn newer(s: &mut State, versions: &Value, tx: &mut Tx) {
    let from = versions["fromVersion"].as_i64().unwrap_or(0);
    let to = versions["toVersion"].as_i64().unwrap_or(0);
    data(s).phase = Phase::NewerSchema(from, to);
    gate::unusable(s, tx);
}

fn failed(s: &mut State, left: Value, tx: &mut Tx) {
    sqlite::sqlite_failure(s, str_at(&left, "reason"));
    gate::unusable(s, tx);
    data(s).phase = Phase::Failed(left);
    s.backend.blocking(
        "app__database_upgrade_failure_log_path",
        |host| Ok::<_, String>(host.database_upgrade().failure_log_path()),
        |s, result, _tx| data(s).log_path = result.unwrap_or_default(),
    );
}

pub(super) fn skip_legacy(s: &mut State, _tx: &mut Tx) {
    run(s, false, false);
}

/// Imports from VRCX; `allow_running` once the user chose to go on anyway.
pub(super) fn migrate(s: &mut State, allow_running: bool) {
    data(s).phase = Phase::Restarting;
    s.backend.call(
        "app__request_legacy_vrcx_migration",
        move |host| async move {
            let runtime = host.legacy_migration();
            if !allow_running && runtime.is_legacy_vrcx_running() {
                return Ok(None);
            }
            let lifecycle = Arc::new(Lifecycle::default());
            runtime
                .request(
                    LegacyMigrationRequestMode::Configured,
                    allow_running,
                    lifecycle.clone(),
                )
                .await
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(Some(lifecycle.restart.load(Ordering::Acquire)))
        },
        |s, result, tx| match result {
            Ok(None) => data(s).phase = Phase::LegacyRunning,
            Ok(Some(true)) => crate::features::login::restart_after_task(s, tx),
            Ok(Some(false)) => run(s, false, false),
            Err(error) => {
                s.ui.toasts.error(format!(
                    "{} {error}",
                    words("service.database_upgrade_service.error.legacy_migration_restart_failed")
                ));
                run(s, false, false);
            }
        },
    );
}

pub(super) fn ask_fresh(s: &mut State, _tx: &mut Tx) {
    s.ui.confirm = Some(
        Confirm::new(
            words("message.database.fresh_start_confirm_title"),
            words("message.database.fresh_start_confirm_description"),
            words("message.database.use_new_database"),
            |s, _tx| start_fresh(s),
        )
        .danger(),
    );
}

fn start_fresh(s: &mut State) {
    let before = data(s).phase.clone();
    data(s).phase = Phase::Restarting;
    s.backend.call(
        "app__database_upgrade_start_fresh",
        |host| async move {
            let lifecycle = Arc::new(Lifecycle::default());
            host.database_upgrade()
                .start_fresh(lifecycle)
                .await
                .map_err(|error| error.to_string())
        },
        move |s, result, tx| match result {
            Ok(_) => crate::features::login::restart_after_task(s, tx),
            Err(error) => {
                data(s).phase = before;
                s.ui.toasts.error(format!(
                    "{} {error}",
                    words("message.database.fresh_start_failed")
                ));
            }
        },
    );
}

/// The newer of the releases that this build can install over itself.
pub(super) fn upgrade_target(releases: &[Value], current: &str) -> Option<String> {
    let current = Version::parse(current)?;
    releases
        .iter()
        .filter(|release| release["updaterType"] == "tauri")
        .filter_map(|release| {
            let name = str_at(release, "canonicalVersion");
            Version::parse(name).map(|version| (version, name))
        })
        .filter(|(version, _)| version.order(&current).is_gt())
        .max_by(|a, b| a.0.order(&b.0))
        .map(|(_, name)| name.to_owned())
}

/// Installs a release that can read the newer data, or opens the downloads.
pub(super) fn update(s: &mut State, _tx: &mut Tx) {
    if data(s).busy {
        return;
    }
    data(s).busy = true;
    s.backend.call(
        "app__app_update_release_get",
        |host| async move {
            let mut releases = Vec::new();
            for channel in ["stable", "beta"] {
                let channel =
                    serde_json::from_value(json!(channel)).map_err(|error| error.to_string())?;
                let found = host.latest_app_update_release_for_channel(channel).await;
                releases.push(common::json(found)?);
            }
            let Some(version) = upgrade_target(&releases, crate::VERSION) else {
                return Ok(false);
            };
            host.install_app_update(&version)
                .await
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(true)
        },
        |s, result, tx| {
            data(s).busy = false;
            match result {
                Ok(true) => crate::features::login::restart(s, tx),
                Ok(false) => {
                    common::open_url(s, tx, RELEASES_PAGE);
                    s.ui.toasts
                        .info(words("message.database.update_opened_download_page"));
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{}: {error}",
                    crate::i18n::t("ui.maintenance.update_failed", "The update failed")
                )),
            }
        },
    );
}

pub(super) fn open_log_folder(s: &mut State, _tx: &mut Tx) {
    s.backend.blocking(
        "app__open_app_data_folder",
        |host| {
            vrcx_0_host_desktop::shell_actions::open_existing_folder(host.app_data_path())
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// `applyUpgrade` as the message catalogue spells it.
pub(super) fn snake(stage: &str) -> String {
    let mut out = String::new();
    for c in stage.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}
