//! The data folder dialog: where it is, where it could go, and the move.

use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Kit, Spinner};
use serde_json::Value;

use super::common::{self, Frame, button, str_at, words, with};
use super::datadir::{self, DataDir};
use crate::state::State;

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let dir = &s.features.maintenance.dir;
    let running = datadir::running(dir);
    let completed = str_at(&dir.status, "state") == "completed";
    let (title, detail) = if completed {
        ("data_dir_migration.completed_title", "data_dir_migration.completed_description")
    } else if running {
        ("data_dir_migration.running_title", "data_dir_migration.running_description")
    } else {
        ("data_dir_migration.title", "data_dir_migration.description")
    };
    let (body, footer) = if completed {
        (vec![target(k, str_at(&dir.status, "targetDir"), None)], finished())
    } else if running {
        moving(k, dir)
    } else if let Some(plan) = &dir.plan {
        choice(k, dir, plan)
    } else {
        (current(k, dir), Vec::new())
    };
    Frame {
        name: "data-dir",
        title: words(title),
        detail: Some(words(detail)),
        width: 560.0,
        body,
        footer: footer_of(k, footer),
        close: (!running).then_some(&common::closes as &dyn Fn(_) -> _),
    }
    .build(k, layer);
}

type Buttons = Vec<(&'static str, String, ButtonVariant, fn(&mut State, &mut rune::Tx))>;

fn footer_of(k: &Kit, buttons: Buttons) -> Vec<El> {
    buttons
        .into_iter()
        .map(|(key, label, variant, press)| button(k, key, &label, variant, press))
        .collect()
}

fn finished() -> Buttons {
    vec![
        (
            "dir-later",
            words("data_dir_migration.restart_later"),
            ButtonVariant::Neutral,
            |s, _tx| super::close(s),
        ),
        (
            "dir-restart",
            words("data_dir_migration.restart_now"),
            ButtonVariant::Contrast,
            crate::features::login::restart,
        ),
    ]
}

fn target(k: &Kit, path: &str, extra: Option<El>) -> El {
    let mut lines = vec![
        common::note(k, words("data_dir_migration.new_folder")),
        text(datadir::display_path(path)).font(k.ty.mono).color(k.c.text_base).wrap_anywhere().w_full(),
    ];
    lines.extend(extra);
    common::boxed(k, lines)
}

fn moving(k: &Kit, dir: &DataDir) -> (Vec<El>, Buttons) {
    let status = &dir.status;
    let cancelling = str_at(status, "state") == "cancelling";
    let phase = status["phase"].as_str().unwrap_or("preparing");
    let copying = phase == "copying";
    let label = if cancelling {
        words("data_dir_migration.cancelling")
    } else {
        words(&format!("data_dir_migration.phase.{phase}"))
    };
    let path = status["targetDir"]
        .as_str()
        .or_else(|| dir.plan.as_ref().and_then(|plan| plan["targetPath"].as_str()))
        .unwrap_or_default();
    let percent = copying.then(|| status["percent"].as_u64()).flatten();
    let body = vec![target(k, path, None), common::progress(k, &label, percent)];
    // Only the copy can be stopped.
    let footer: Buttons = if copying && !cancelling {
        vec![(
            "dir-cancel",
            words("common.actions.cancel"),
            ButtonVariant::Neutral,
            datadir::cancel,
        )]
    } else {
        Vec::new()
    };
    (body, footer)
}

fn current(k: &Kit, dir: &DataDir) -> Vec<El> {
    let Some(state) = &dir.state else { return vec![Spinner::new().build(k)] };
    let source = str_at(state, "source");
    let source = words(&format!("view.settings.advanced.advanced.data_directory.source_{source}"));
    let mut body = vec![common::boxed(
        k,
        [
            common::note(
                k,
                with(
                    "view.settings.advanced.advanced.data_directory.description",
                    &[("source", &source)],
                ),
            ),
            text(datadir::display_path(str_at(state, "currentDir")))
                .font(k.ty.mono)
                .color(k.c.text_base)
                .wrap()
                .w_full(),
        ],
    )];
    if state["cliOverride"] == true {
        body.push(common::warning(
            k,
            words("view.settings.advanced.advanced.data_directory.cli_override"),
        ));
    } else {
        if state["pendingMigration"] == true {
            body.push(common::note(k, words("data_dir_migration.completed_description")));
            body.push(common::actions([button(
                k,
                "dir-restart-pending",
                &words("data_dir_migration.restart_now"),
                ButtonVariant::Contrast,
                crate::features::login::restart,
            )]));
        }
        let mut buttons = vec![button(
            k,
            "dir-choose",
            &words("view.settings.advanced.advanced_ui.storage.change_folder"),
            ButtonVariant::Neutral,
            datadir::choose,
        )];
        if str_at(state, "currentDir") != str_at(state, "defaultDir") {
            buttons.push(button(
                k,
                "dir-default",
                &words("view.settings.advanced.advanced_ui.storage.restore_default"),
                ButtonVariant::Neutral,
                datadir::restore_default,
            ));
        }
        body.push(common::actions(buttons));
    }
    body.extend(leftover(k, &state["cleanupPending"]));
    body
}

fn leftover(k: &Kit, pending: &Value) -> Option<El> {
    let old = pending["oldDir"].as_str()?.to_owned();
    let bytes = pending["bytes"].as_u64().unwrap_or(0);
    let words_of = with(
        "data_dir_migration.cleanup.settings_description",
        &[("path", &datadir::display_path(&old)), ("size", &common::bytes(bytes))],
    );
    let mut buttons = vec![button(
        k,
        "dir-cleanup",
        &words("data_dir_migration.cleanup.action"),
        ButtonVariant::Danger,
        move |s, _tx| datadir::ask_cleanup(s, &old, bytes),
    )];
    if pending["dismissed"] != true {
        buttons.push(button(
            k,
            "dir-dismiss",
            &words("data_dir_migration.cleanup.dismiss"),
            ButtonVariant::Neutral,
            datadir::dismiss_cleanup,
        ));
    }
    Some(common::boxed(
        k,
        [
            text(words("data_dir_migration.cleanup.settings_title"))
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
            common::note(k, words_of),
            common::actions(buttons),
        ],
    ))
}

fn mode_row(k: &Kit, mode: &'static str, chosen: bool) -> El {
    let explain = if mode == "migrate" {
        "data_dir_migration.contents_notice".to_owned()
    } else {
        format!("data_dir_migration.mode_description.{mode}")
    };
    let border = if chosen { k.c.border_strong } else { k.c.border_muted };
    let label = words(&format!("data_dir_migration.mode.{mode}"));
    col()
        .key(format!("dir-mode:{mode}"))
        .role("radio")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .gap(4.0)
        .padding(12.0)
        .radius(8.0)
        .border(1.0, border)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| s.features.maintenance.dir.mode = mode)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(text(if chosen { "●" } else { "○" }).font(k.ty.ui).color(k.c.text_base))
                .child(text(label).font(k.ty.ui_medium).color(k.c.text_base)),
        )
        .child(common::note(k, words(&explain)))
}

fn choice(k: &Kit, dir: &DataDir, plan: &Value) -> (Vec<El>, Buttons) {
    let foreign = (str_at(plan, "targetState") == "foreignContent")
        .then(|| common::note(k, words("data_dir_migration.target.foreignContent")));
    let mut body = vec![target(k, str_at(plan, "targetPath"), foreign)];
    body.extend(datadir::modes(plan).map(|mode| mode_row(k, mode, dir.mode == mode)));
    let small = datadir::too_small(plan);
    if dir.mode == "migrate" {
        let required = common::bytes(plan["requiredBytes"].as_u64().unwrap_or(0));
        let available = common::bytes(plan["availableBytes"].as_u64().unwrap_or(0));
        body.push(common::note(
            k,
            with(
                "data_dir_migration.space_summary",
                &[("required", &required), ("available", &available)],
            ),
        ));
        if small {
            body.push(common::warning(k, words("data_dir_migration.insufficient_space")));
        }
        if str_at(plan, "targetState") == "existingProfile" {
            body.push(common::warning(k, words("data_dir_migration.target.existingProfile")));
        }
    }
    body.push(common::warning(k, words("data_dir_migration.unsupported_storage_warning")));
    body.push(common::actions([button(
        k,
        "dir-backup-first",
        &words("data_dir_migration.create_backup_first"),
        ButtonVariant::Neutral,
        |s, _tx| s.ui.open = Some("maintenance:profile-backup".into()),
    )]));
    let start = match dir.mode {
        "adoptExisting" => "data_dir_migration.start_existing",
        "freshStart" => "data_dir_migration.start_fresh",
        _ => "data_dir_migration.start",
    };
    let mut footer: Buttons = vec![(
        "dir-back",
        words("common.actions.cancel"),
        ButtonVariant::Neutral,
        |s, _tx| s.features.maintenance.dir.plan = None,
    )];
    // Without room there is nothing to start.
    if !(dir.mode == "migrate" && small) {
        footer.push(("dir-start", words(start), ButtonVariant::Contrast, datadir::start));
    }
    (body, footer)
}
