//! The restore question, its progress and a failed restore.

use rune::El;
use rune_kit::{ButtonVariant, Dialog, Kit};

use super::common::{self, button, str_at, words};
use super::restore::{self, Flow};
use crate::state::State;

fn simple(k: &Kit, layer: &mut Vec<El>, dialog: Dialog, body: Vec<El>) {
    let content = rune::col().w_full().px(16.0).pb(16.0).gap(10.0).children(body);
    dialog.open(true).width(480.0).fit().child(content).build(k, layer);
}

pub(super) fn flow(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.restore;
    let (title, detail) = match &data.flow {
        Flow::Closed => return,
        Flow::Validating => (
            "profile_backup.validating_restore",
            "profile_backup.restore_validation_description",
        ),
        Flow::Confirm(_) => (
            "profile_backup.restore_confirm_title",
            "profile_backup.restore_confirm_description",
        ),
        Flow::Preparing => (
            "profile_backup.preparing_restore",
            "profile_backup.restore_prepare_description",
        ),
    };
    let dialog = Dialog::new("maintenance-restore", words(title)).description(words(detail));
    let mut body = Vec::new();
    let dialog = match &data.flow {
        Flow::Confirm(validation) => {
            let manifest = &validation["manifest"];
            body.push(common::note(k, words("profile_backup.backup_verified")));
            let version = manifest["dbVersion"].to_string();
            let rows = [
                ("profile_backup.created_at", common::date(str_at(manifest, "createdAt"))),
                ("profile_backup.app_version", str_at(manifest, "appVersion").to_owned()),
                ("profile_backup.database_version", version),
                ("profile_backup.source_file", str_at(validation, "sourceFileName").to_owned()),
            ];
            body.push(common::boxed(
                k,
                rows.map(|(key, value)| common::note(k, crate::i18n::labelled(words(key), &value))),
            ));
            body.push(common::actions([
                button(
                    k,
                    "restore-cancel",
                    &words("common.actions.cancel"),
                    ButtonVariant::Neutral,
                    |s, _tx| restore::cancel(s),
                ),
                button(
                    k,
                    "restore-confirm",
                    &words("profile_backup.restore_and_restart"),
                    ButtonVariant::Danger,
                    restore::confirm,
                ),
            ]));
            dialog.on_close(restore::cancel)
        }
        _ => {
            let (label, percent) = data.progress.as_ref().map_or_else(
                || (words(title), None),
                |progress| {
                    (words(restore::phase_key(progress)), progress["percent"].as_u64())
                },
            );
            body.push(common::progress(k, &label, percent));
            dialog.close_disabled(true)
        }
    };
    simple(k, layer, dialog, body);
}

pub(super) fn failed(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(result) = &s.features.maintenance.restore.failed else { return };
    let close = |s: &mut State| s.features.maintenance.restore.failed = None;
    let detail = words(if str_at(result, "dataDisposition") == "rolledBack" {
        "profile_backup.restore_failed_rolled_back"
    } else {
        "profile_backup.restore_failed_unchanged"
    });
    let code = str_at(&result["failure"], "code");
    let failure = if result["failure"].is_null() {
        words("profile_backup.restore_failure.unknown")
    } else {
        words(restore::failure_key(code))
    };
    let mut lines = vec![common::note(k, failure)];
    let file = str_at(result, "sourceFileName");
    if !file.is_empty() {
        lines.push(common::note(k, file));
    }
    let body = vec![
        common::boxed(k, lines),
        common::actions([button(
            k,
            "restore-failed-close",
            &words("common.actions.close"),
            ButtonVariant::Contrast,
            move |s, _tx| close(s),
        )]),
    ];
    let dialog = Dialog::new("maintenance-restore-failed", words("profile_backup.restore_failed_title"))
        .description(detail)
        .on_close(close);
    simple(k, layer, dialog, body);
}
