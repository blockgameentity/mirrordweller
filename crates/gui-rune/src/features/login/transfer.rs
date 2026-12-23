//! Bringing data over from VRCX, restoring a backup, and the restart both need.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use rune::{FileDialogOptions, Tx};
use vrcx_0_runtime_host_desktop::{LegacyMigrationLifecycle, LegacyMigrationRequestMode};

use super::auto;
use super::settings::{Migration, Restore};
use crate::backend::events::Event;
use crate::backend::Host;
use crate::i18n;
use crate::state::State;

fn stop_services(host: &Arc<Host>, tasks: &tokio::runtime::Handle) {
    let flushing = Arc::clone(host);
    host.stop_for_application_exit("application-exit", || {
        tasks.block_on(async move {
            flushing.shutdown_telemetry_flush().await;
            flushing.leave_feed_logger().await;
        });
    });
}

/// Stops the services, starts a fresh copy of the app and quits this one.
pub fn restart(s: &mut State, tx: &mut Tx) {
    if crate::features::maintenance::may_exit(s) {
        restart_after_task(s, tx);
    }
}

/// The restart a finished task asks for, while it still counts as running.
pub fn restart_after_task(s: &mut State, _tx: &mut Tx) {
    s.backend.call(
        "app_restart_application",
        |host| async move {
            let tasks = tokio::runtime::Handle::current();
            tokio::task::spawn_blocking(move || {
                stop_services(&host, &tasks);
                host.release_profile_lock();
                crate::features::desktop::spawn_replacement()?;
                Ok::<_, std::io::Error>(())
            })
            .await
            .map_err(std::io::Error::other)?
        },
        |s, result, tx| match result {
            Ok(()) => tx.quit(),
            Err(error) => s.ui.toasts.error(format!(
                "{} {error}",
                i18n::t(
                    "ui.login.restart_failed",
                    "Restart VRCX-0 yourself to finish."
                )
            )),
        },
    );
}

/// The migration asks to restart from inside its own call; this remembers it.
#[derive(Default)]
struct Lifecycle {
    restart: AtomicBool,
}

impl LegacyMigrationLifecycle for Lifecycle {
    // Services are stopped by the restart itself.
    fn stop_runtime_services(&self) {}

    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }
}

pub(super) fn check_migration(s: &mut State) {
    auto::cancel_countdown(s);
    s.features.login.settings.migration = Migration::Checking;
    s.backend.call(
        "app_get_legacy_vrcx_force_migration_status",
        |host| async move { host.legacy_migration().force_status().await },
        |s, result, _tx| {
            if s.features.login.settings.migration != Migration::Checking {
                return;
            }
            const PREFIX: &str = "view.settings.advanced.advanced.database_cleanup";
            s.features.login.settings.migration = match result {
                Ok(status) if status.available => Migration::Confirm {
                    path: status.db_path.unwrap_or_default(),
                },
                Ok(status) => Migration::Unavailable(status.reason.unwrap_or_else(|| {
                    i18n::display(&format!("{PREFIX}.legacy_migration_not_available"))
                })),
                Err(error) => Migration::Unavailable(i18n::display_with(
                    &format!("{PREFIX}.legacy_migration_failed"),
                    &[("error", &error)],
                )),
            };
        },
    );
}

/// Runs the import, stopping to ask first when VRCX is still open.
pub(super) fn run_migration(s: &mut State, allow_running: bool) {
    s.features.login.settings.migration = Migration::Working;
    s.backend.call(
        "app_request_legacy_vrcx_force_migration",
        move |host| async move {
            if !allow_running && host.legacy_migration().is_legacy_vrcx_running() {
                return Ok(None);
            }
            let lifecycle = Arc::new(Lifecycle::default());
            host.legacy_migration()
                .request(
                    LegacyMigrationRequestMode::Force,
                    allow_running,
                    lifecycle.clone(),
                )
                .await
                .map(|_| Some(lifecycle.restart.load(Ordering::Acquire)))
        },
        |s, result, tx| {
            const PREFIX: &str = "view.settings.advanced.advanced.database_cleanup";
            match result {
                Ok(None) => s.features.login.settings.migration = Migration::VrcxRunning,
                Ok(Some(true)) => restart_after_task(s, tx),
                Ok(Some(false)) => {
                    s.features.login.settings.migration = Migration::Closed;
                    s.ui.toasts.info(i18n::display(&format!(
                        "{PREFIX}.legacy_migration_restart_manually"
                    )));
                }
                Err(error) => {
                    s.features.login.settings.migration =
                        Migration::Unavailable(i18n::display_with(
                            &format!("{PREFIX}.legacy_migration_failed"),
                            &[("error", &error)],
                        ));
                }
            }
        },
    );
}

/// Asks for a backup file, checks it, then asks before restoring it.
pub(super) fn choose_backup(s: &mut State, tx: &mut Tx) {
    auto::cancel_countdown(s);
    if s.features.login.busy() || !matches!(s.features.login.settings.restore, Restore::Closed) {
        return;
    }
    let options = FileDialogOptions {
        title: i18n::display("profile_backup.restore_from_backup"),
        ..FileDialogOptions::default()
    }
    .filter(
        i18n::display("profile_backup.file_filter"),
        &["vrcx0backup"],
    );
    tx.pick_file(options, |s: &mut State, result, _tx| match result {
        Ok(Some(file)) => {
            if let Some(path) = file.path() {
                validate(s, path.to_path_buf());
            }
        }
        Ok(None) => {}
        Err(_) => {
            s.ui.toasts
                .error(i18n::display("profile_backup.file_selection_failed"))
        }
    });
}

fn validate(s: &mut State, path: std::path::PathBuf) {
    s.features.login.settings.restore = Restore::Validating {
        percent: None,
        phase: String::new(),
    };
    s.backend.blocking(
        "app_profile_restore_validate",
        move |host| {
            host.register_host_file_access(&path);
            host.profile_backup()
                .validate_restore(path.to_string_lossy().into_owned())
        },
        |s, result, _tx| {
            let restore = &mut s.features.login.settings.restore;
            *restore = Restore::Closed;
            match result {
                Ok(outcome) => match outcome.validation {
                    Some(validation) => *restore = Restore::Confirm(Box::new(validation)),
                    None => {
                        s.ui.toasts
                            .error(failure_message(outcome.failure.map(|it| it.code)))
                    }
                },
                Err(_) => {
                    s.ui.toasts
                        .error(i18n::display("profile_backup.restore_validation_failed"))
                }
            }
        },
    );
}

pub(super) fn confirm_restore(s: &mut State) {
    let Restore::Confirm(validation) = &s.features.login.settings.restore else {
        return;
    };
    let sha = validation.staged_sha256.clone();
    s.features.login.settings.restore = Restore::Preparing {
        percent: None,
        phase: String::new(),
    };
    s.backend.blocking(
        "app_profile_restore_request",
        move |host| Ok::<_, String>(host.profile_backup().request_restore(sha)),
        |s, result, tx| match result {
            Ok(request) if request.restart_required => restart_after_task(s, tx),
            Ok(request) => {
                if request.outcome.validation.is_none() {
                    s.features.login.settings.restore = Restore::Closed;
                    s.ui.toasts
                        .error(failure_message(request.outcome.failure.map(|it| it.code)));
                }
            }
            Err(_) => {
                s.features.login.settings.restore = Restore::Closed;
                s.ui.toasts
                    .error(i18n::display("profile_backup.restore_request_failed"));
            }
        },
    );
}

pub(super) fn discard_restore(s: &mut State) {
    if !matches!(s.features.login.settings.restore, Restore::Confirm(_)) {
        return;
    }
    s.features.login.settings.restore = Restore::Closed;
    s.backend.blocking(
        "app_profile_restore_discard_staged",
        |host| host.profile_backup().discard_staged_restore(),
        |s, result, _tx| {
            if result.is_err() {
                s.ui.toasts.error(i18n::display("profile_backup.error.io"));
            }
        },
    );
}

pub(super) fn restore_progress(s: &mut State, event: &Event) {
    let percent = event.payload["percent"]
        .as_u64()
        .map(|value| value.min(100) as u8);
    let phase = event.payload["phase"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    match &mut s.features.login.settings.restore {
        Restore::Validating {
            percent: at,
            phase: step,
        }
        | Restore::Preparing {
            percent: at,
            phase: step,
        } => {
            *at = percent;
            *step = phase;
        }
        _ => {}
    }
}

/// `profileRestoreFailureKey`.
fn failure_message(code: Option<vrcx_0_contracts::ProfileRestoreFailureCode>) -> String {
    use vrcx_0_contracts::ProfileRestoreFailureCode as Code;
    i18n::display(match code {
        Some(Code::OperationBusy) => "profile_backup.error.busy",
        Some(Code::PendingRestore) => "profile_backup.error.pending_restore",
        Some(Code::PendingDataDirMigration) => "data_dir_migration.error.pendingMigration",
        Some(Code::InvalidArchive | Code::InvalidEntries | Code::InvalidAppVersion) => {
            "profile_backup.error.invalid_archive"
        }
        Some(Code::UnsupportedManifestVersion) => "profile_backup.error.unsupported_manifest",
        Some(Code::NewerAppVersion) => "profile_backup.error.newer_app_version",
        Some(Code::NewerDatabaseVersion) => "profile_backup.error.newer_database_version",
        Some(Code::ContentSizeMismatch | Code::ContentHashMismatch) => {
            "profile_backup.error.checksum_mismatch"
        }
        Some(Code::ValidationExpired) => "profile_backup.error.validation_expired",
        Some(Code::DatabaseCheckFailed | Code::DatabaseVersionMismatch) => {
            "profile_backup.error.database_corrupt"
        }
        Some(Code::NotProfileDatabase) => "profile_backup.error.not_vrcx0_profile",
        Some(Code::StagingCorrupted) => "profile_backup.restore_failure.staging_corrupted",
        Some(Code::DatabaseOpenFailed) => "profile_backup.restore_failure.db_open_failed",
        Some(Code::Io) => "profile_backup.error.io",
        None => "profile_backup.error.unknown",
    })
}
