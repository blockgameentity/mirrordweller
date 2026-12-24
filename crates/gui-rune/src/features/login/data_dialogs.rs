//! The two ways of bringing data in: from VRCX, and from a backup.

use rune::{col, row, text, El};
use rune_kit::{ButtonVariant, Dialog, Kit, Progress, Spinner};

use super::dialogs::{actions, button, cancel_label, muted};
use super::settings::{Migration, Restore};
use super::transfer;
use crate::i18n;
use crate::state::State;

const MIGRATION_PREFIX: &str = "view.settings.advanced.advanced.database_cleanup";
const RUNNING_PREFIX: &str = "message.database";

fn close_migration(s: &mut State) {
    if s.features.login.settings.migration != Migration::Working {
        s.features.login.settings.migration = Migration::Closed;
    }
}

pub(super) fn migration(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let state = &s.features.login.settings.migration;
    let title = i18n::display(&format!("{MIGRATION_PREFIX}.legacy_migration"));
    let cancel = || {
        button(
            k,
            "login-migrate-cancel",
            cancel_label(),
            ButtonVariant::Neutral,
            false,
            close_migration,
        )
    };
    let (title, description, body) = match state {
        Migration::Closed => return,
        Migration::Checking => (title, String::new(), row().child(Spinner::new().build(k))),
        Migration::Working => (title, String::new(), row().child(Spinner::new().build(k))),
        Migration::Unavailable(reason) => (
            title,
            reason.clone(),
            actions([button(
                k,
                "login-migrate-close",
                i18n::display("common.actions.close"),
                ButtonVariant::Neutral,
                false,
                close_migration,
            )]),
        ),
        Migration::Confirm { path } => {
            let path = if path.is_empty() {
                "%APPDATA%\\VRCX"
            } else {
                path
            };
            (
                i18n::display(&format!(
                    "{MIGRATION_PREFIX}.legacy_migration_confirm_title"
                )),
                i18n::display_with(
                    &format!("{MIGRATION_PREFIX}.legacy_migration_confirm_description"),
                    &[("path", path)],
                ),
                actions([
                    cancel(),
                    button(
                        k,
                        "login-migrate-confirm",
                        i18n::display(&format!("{MIGRATION_PREFIX}.legacy_migration_confirm")),
                        ButtonVariant::Danger,
                        false,
                        |s| transfer::run_migration(s, false),
                    ),
                ]),
            )
        }
        Migration::VrcxRunning => (
            i18n::display(&format!("{RUNNING_PREFIX}.legacy_vrcx_running_title")),
            i18n::display(&format!("{RUNNING_PREFIX}.legacy_vrcx_running_description")),
            actions([
                cancel(),
                button(
                    k,
                    "login-migrate-again",
                    i18n::display(&format!("{RUNNING_PREFIX}.legacy_vrcx_check_again")),
                    ButtonVariant::Neutral,
                    false,
                    |s| transfer::run_migration(s, false),
                ),
                button(
                    k,
                    "login-migrate-force",
                    i18n::display(&format!("{RUNNING_PREFIX}.legacy_vrcx_force_migration")),
                    ButtonVariant::Danger,
                    false,
                    |s| transfer::run_migration(s, true),
                ),
            ]),
        ),
    };
    let working = *state == Migration::Working;
    Dialog::new("login-migration", title)
        .open(true)
        .description(description)
        .width(480.0)
        .fit()
        .click_outside(false)
        .close_disabled(working)
        .child(body)
        .on_close(close_migration)
        .build(k, layer);
}

fn phase_label(phase: &str, fallback: &str) -> String {
    let key = match phase {
        "copyArchive" => "copy",
        "extractDatabase" => "extract",
        "checkDatabase" => "database_check",
        "verifyStaging" => "verify_staging",
        _ => return fallback.to_owned(),
    };
    i18n::display(&format!("profile_backup.restore_progress_{key}"))
}

fn progress(k: &Kit, percent: Option<u8>, label: String) -> El {
    let line = match percent {
        Some(percent) => format!("{label} · {percent}%"),
        None => label,
    };
    col()
        .w_full()
        .gap(8.0)
        .child(muted(k, line))
        .child(Progress::new(percent.map(|percent| f32::from(percent) / 100.0)).build(k))
}

pub(super) fn restore(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let (title, description, body) = match &s.features.login.settings.restore {
        Restore::Closed => return,
        Restore::Validating { percent, phase } => {
            let title = i18n::display("profile_backup.validating_restore");
            let body = progress(k, *percent, phase_label(phase, &title));
            (
                title,
                i18n::display("profile_backup.restore_validation_description"),
                body,
            )
        }
        Restore::Preparing { percent, phase } => {
            let title = i18n::display("profile_backup.preparing_restore");
            let body = progress(k, *percent, phase_label(phase, &title));
            (
                title,
                i18n::display("profile_backup.restore_prepare_description"),
                body,
            )
        }
        Restore::Confirm(validation) => {
            let manifest = &validation.manifest;
            let created = chrono::DateTime::parse_from_rfc3339(&manifest.created_at).map_or_else(
                |_| manifest.created_at.clone(),
                |at| {
                    at.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                },
            );
            let facts = [
                ("profile_backup.created_at", created),
                ("profile_backup.app_version", manifest.app_version.clone()),
                (
                    "profile_backup.database_version",
                    manifest.db_version.to_string(),
                ),
                (
                    "profile_backup.source_file",
                    validation.source_file_name.clone(),
                ),
            ];
            let body = col()
                .w_full()
                .gap(6.0)
                .child(
                    text(i18n::display("profile_backup.backup_verified"))
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                )
                .child(muted(k, i18n::display("profile_backup.checks_passed")))
                .children(facts.into_iter().map(|(label, value)| {
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            text(i18n::display(label))
                                .font(k.ty.small)
                                .color(k.c.text_muted)
                                .w(130.0),
                        )
                        .child(
                            text(value)
                                .font(k.ty.small_medium)
                                .color(k.c.text_base)
                                .wrap()
                                .grow(1.0)
                                .w(0.0),
                        )
                }))
                .child(actions([
                    button(
                        k,
                        "login-restore-cancel",
                        cancel_label(),
                        ButtonVariant::Neutral,
                        false,
                        transfer::discard_restore,
                    ),
                    button(
                        k,
                        "login-restore-confirm",
                        i18n::display("profile_backup.restore_and_restart"),
                        ButtonVariant::Danger,
                        false,
                        transfer::confirm_restore,
                    ),
                ]));
            (
                i18n::display("profile_backup.restore_confirm_title"),
                i18n::display("profile_backup.restore_confirm_description"),
                body,
            )
        }
    };
    let confirming = matches!(s.features.login.settings.restore, Restore::Confirm(_));
    Dialog::new("login-restore", title)
        .open(true)
        .description(description)
        .width(520.0)
        .fit()
        .click_outside(false)
        .close_disabled(!confirming)
        .child(body)
        .on_close(transfer::discard_restore)
        .build(k, layer);
}
