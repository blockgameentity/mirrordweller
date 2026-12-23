//! The profile backup dialog.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Spinner, Switch};
use serde_json::Value;

use super::backup::{self, Backup, StatusAction};
use super::backup_auto;
use super::common::{self, Frame, button, str_at, words};
use super::restore;
use crate::i18n;
use crate::state::State;

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let backups = &s.features.maintenance.backup;
    let mut body = Vec::new();
    match &backups.settings {
        Some(settings) => {
            body.extend(automatic(k, backups, settings));
            // One at a time, whether this window or the schedule started it.
            let running = backups.busy || str_at(&backups.status, "state") == "running";
            body.push(common::heading(k, words("profile_backup.manual_backup")));
            body.push(common::line(
                k,
                &words("profile_backup.manual_backup"),
                Some(&words("profile_backup.manual_backup_description")),
                Button::new(words("profile_backup.backup_now"))
                    .variant(ButtonVariant::Contrast)
                    .disabled(running)
                    .on_press_tx(backup::backup_now)
                    .build(k)
                    .key("backup-now"),
            ));
            body.push(common::heading(k, words("profile_backup.restore")));
            body.push(common::line(
                k,
                &words("profile_backup.restore"),
                Some(&words("profile_backup.restore_description")),
                button(
                    k,
                    "backup-restore",
                    &words("profile_backup.restore_from_backup"),
                    ButtonVariant::Neutral,
                    restore::choose,
                ),
            ));
        }
        None if backups.loading => body.push(Spinner::new().build(k)),
        None => body.push(button(
            k,
            "backup-retry",
            &words("common.action.retry"),
            ButtonVariant::Neutral,
            |s, _tx| backup::load(s),
        )),
    }
    body.extend(rollback(k, backups));
    Frame {
        name: "profile-backup",
        title: words("profile_backup.header"),
        detail: Some(words("profile_backup.tools_description")),
        width: 620.0,
        body,
        footer: Vec::new(),
        close: Some(&common::closes),
    }
    .build(k, layer);
}

fn automatic(k: &Kit, backups: &Backup, settings: &Value) -> Vec<El> {
    let on = settings["autoEnabled"] == true;
    let switch = Switch::new(on)
        .label(words("profile_backup.enable_automatic"))
        .hide_label()
        .on_toggle_tx(move |s: &mut State, tx| backup_auto::set_auto(s, !on, tx))
        .build(k)
        .key("backup-auto");
    let mut out = vec![common::line(
        k,
        &words("profile_backup.automatic"),
        Some(&words("profile_backup.automatic_description")),
        switch,
    )];
    out.extend(status(k, backups));

    let last = settings["lastAutoAt"]
        .as_str()
        .map_or_else(|| words("profile_backup.no_automatic_backup"), common::date);
    out.push(common::note(
        k,
        format!("{}: {last}", words("profile_backup.last_automatic_backup")),
    ));
    let folder = str_at(settings, "autoTargetDir");
    let folder =
        if folder.is_empty() { words("profile_backup.location_not_set") } else { folder.to_owned() };
    out.push(common::line(
        k,
        &folder,
        None,
        button(
            k,
            "backup-folder",
            &words("profile_backup.change_folder"),
            ButtonVariant::Neutral,
            backup_auto::choose_folder,
        ),
    ));
    let days = settings["autoIntervalDays"].as_u64().unwrap_or(7);
    out.push(common::line(
        k,
        &words("profile_backup.interval"),
        None,
        stepper(k, "autoIntervalDays", format!("{days} {}", words("profile_backup.days"))),
    ));
    out.push(common::line(
        k,
        &words("profile_backup.keep_count"),
        None,
        stepper(k, "autoRetainExtra", backup::kept(settings).to_string()),
    ));
    out
}

fn stepper(k: &Kit, field: &'static str, shown: String) -> El {
    let step = |sign: &str, by: i64| {
        let name = step_name(field, by);
        button(k, &format!("step:{field}:{by}"), sign, ButtonVariant::Neutral, move |s, _tx| {
            backup::step(s, field, by);
        })
        .label(name.clone())
        .help(name)
    };
    row()
        .gap(6.0)
        .items_center()
        .child(step("−", -1))
        .child(text(shown).font(k.ty.ui).color(k.c.text_base).w(72.0))
        .child(step("+", 1))
}

/// A sign alone says nothing about what it changes.
fn step_name(field: &str, by: i64) -> String {
    match (field, by < 0) {
        ("autoIntervalDays", true) => i18n::t("ui.maintenance.backup_more_often", "Back up more often"),
        ("autoIntervalDays", false) => i18n::t("ui.maintenance.backup_less_often", "Back up less often"),
        (_, true) => i18n::t("ui.maintenance.keep_fewer", "Keep fewer backups"),
        (_, false) => i18n::t("ui.maintenance.keep_more", "Keep more backups"),
    }
}

/// A running backup, or why the last one could not be finished.
fn status(k: &Kit, backups: &Backup) -> Option<El> {
    let status = &backups.status;
    let state = str_at(status, "state");
    let title = match state {
        "running" if str_at(status, "kind") == "auto" => "profile_backup.automatic_running",
        "running" => "profile_backup.manual_running",
        "retryable" => "profile_backup.retryable_title",
        "error" => "profile_backup.error_title",
        _ => return None,
    };
    let mut lines = vec![text(words(title)).font(k.ty.ui_medium).color(k.c.text_base)];
    if state == "running" {
        let percent = status["percent"].as_u64();
        lines.push(common::progress(k, &words(backup::phase_key(status)), percent));
        lines.push(common::note(k, words("profile_backup.background_backup_notice")));
        return Some(common::boxed(k, lines));
    }
    lines.push(common::warning(k, words(backup::error_key(str_at(&status["error"], "code")))));
    if let Some(path) = status["error"]["path"].as_str() {
        lines.push(common::note(k, path));
    }
    let action = |key: &str, label: &str, action: StatusAction| {
        button(k, key, &words(label), ButtonVariant::Neutral, move |s, _tx| {
            backup::status_action(s, action);
        })
    };
    let buttons = if state == "retryable" {
        vec![
            button(
                k,
                "backup-discard",
                &words("profile_backup.discard_backup"),
                ButtonVariant::Danger,
                |s, _tx| backup::ask_discard(s),
            ),
            action("backup-retry-save", "profile_backup.retry_save", StatusAction::Retry),
        ]
    } else {
        vec![action("backup-dismiss", "profile_backup.dismiss_error", StatusAction::Dismiss)]
    };
    lines.push(common::actions(buttons));
    Some(common::boxed(k, lines))
}

fn rollback(k: &Kit, backups: &Backup) -> Option<El> {
    let kept = backups.rollback.as_ref()?;
    if kept["count"].as_u64().unwrap_or(0) == 0 {
        return None;
    }
    let allowed = kept["cleanupAllowed"] == true;
    let detail = words(if allowed {
        "profile_backup.rollback_retained_description"
    } else {
        "profile_backup.rollback_cleanup_protected"
    });
    let mut lines = vec![
        text(words("profile_backup.rollback_data_retained"))
            .font(k.ty.ui_medium)
            .color(k.c.text_base),
        common::note(k, detail),
    ];
    if backups.clearing {
        lines.push(Spinner::new().build(k));
    } else if allowed {
        lines.push(common::actions([button(
            k,
            "backup-clear-rollback",
            &words("profile_backup.clear_rollback"),
            ButtonVariant::Danger,
            |s, _tx| backup::ask_clear_rollback(s),
        )]));
    }
    Some(col().w_full().pt(8.0).child(common::boxed(k, lines)))
}
