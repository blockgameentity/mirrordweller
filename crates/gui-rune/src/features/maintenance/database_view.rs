//! The dialog that covers the app while the database is not usable.

use rune::{El, col, el};
use rune_kit::{ButtonVariant, Kit};

use super::common::{self, Frame, button, str_at, words, with};
use super::database::{self, Phase};
use super::gate;
use crate::state::State;

const ISSUES: &str = "https://github.com/blockgameentity/mirrordweller/issues/new?template=bug_report.yml";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";
const OPEN: &str = "maintenance:database";

struct Shown {
    title: &'static str,
    detail: String,
    body: Vec<El>,
    footer: Vec<El>,
}

pub(super) fn upgrade(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.database;
    let fresh = |k: &Kit| {
        button(
            k,
            "database-fresh",
            &words("message.database.use_new_database"),
            ButtonVariant::Danger,
            database::ask_fresh,
        )
    };
    let shown = match &data.phase {
        Phase::Idle | Phase::Running(false) if s.ui.open.as_deref() != Some(OPEN) => {
            return block(s, layer);
        }
        Phase::Idle | Phase::Running(false) => return ready(s, k, layer),
        Phase::Running(true) if data.timing.shown.is_none() => return block(s, layer),
        Phase::Running(true) => {
            let stage = format!(
                "message.database.upgrade_stage.{}",
                database::snake(&data.stage)
            );
            let percent = (data.total > 0).then(|| data.done.min(data.total) * 100 / data.total);
            Shown {
                title: "message.database.upgrade_in_progress_title",
                detail: words("message.database.upgrade_keep_open"),
                body: vec![common::progress(
                    k,
                    &if data.timing.detail { words(&stage) } else { String::new() },
                    percent,
                )],
                footer: Vec::new(),
            }
        }
        Phase::Restarting => Shown {
            title: "message.database.migration_restarting_title",
            detail: words("message.database.upgrade_keep_open"),
            body: vec![common::progress(k, &words("common.loading"), None)],
            footer: Vec::new(),
        },
        Phase::AskLegacy => Shown {
            title: "message.database.migration_found_title",
            detail: words("message.database.migration_found_description"),
            body: Vec::new(),
            footer: vec![
                button(
                    k,
                    "database-skip",
                    &words("message.database.migration_skip"),
                    ButtonVariant::Neutral,
                    database::skip_legacy,
                ),
                button(
                    k,
                    "database-migrate",
                    &words("dialog.system.action.migrate_and_restart"),
                    ButtonVariant::Contrast,
                    |s, _tx| database::migrate(s, false),
                ),
            ],
        },
        Phase::LegacyRunning => Shown {
            title: "message.database.legacy_vrcx_running_title",
            detail: words("message.database.legacy_vrcx_running_description"),
            body: Vec::new(),
            footer: vec![
                button(
                    k,
                    "database-force",
                    &words("message.database.legacy_vrcx_force_migration"),
                    ButtonVariant::Danger,
                    |s, _tx| database::migrate(s, true),
                ),
                button(
                    k,
                    "database-again",
                    &words("message.database.legacy_vrcx_check_again"),
                    ButtonVariant::Contrast,
                    |s, _tx| database::migrate(s, false),
                ),
            ],
        },
        Phase::NewerSchema(from, to) => Shown {
            title: "message.database.newer_schema_title",
            detail: with(
                "service.database_upgrade_service.error.newer_schema_requires_newer_app",
                &[("value", &from.to_string()), ("value2", &to.to_string())],
            ),
            body: Vec::new(),
            footer: {
                let mut footer = vec![
                    fresh(k),
                    common::link(
                        k,
                        "database-discord",
                        &words("message.database.contact_discord"),
                        DISCORD,
                    ),
                ];
                if !data.busy {
                    footer.push(button(
                        k,
                        "database-update",
                        &words("message.database.update_to_latest"),
                        ButtonVariant::Contrast,
                        database::update,
                    ));
                }
                footer
            },
        },
        Phase::Failed(left) => failed(s, k, left, fresh),
    };
    Frame {
        name: "database",
        title: words(shown.title),
        detail: Some(shown.detail),
        width: 600.0,
        body: shown.body,
        footer: shown.footer,
        close: None,
    }
    .build(k, layer);
}

fn failed(s: &State, k: &Kit, left: &serde_json::Value, fresh: impl Fn(&Kit) -> El) -> Shown {
    let data = &s.features.maintenance.database;
    let mut body = Vec::new();
    for (value, label) in [
        (str_at(left, "reason"), "message.database.failure_reason"),
        (str_at(left, "workDbPath"), "message.database.preserved_work_database"),
        (data.log_path.as_str(), "message.database.failure_record"),
    ] {
        if !value.is_empty() {
            body.push(
                col()
                    .gap(2.0)
                    .child(common::heading(k, words(label)))
                    .child(common::note(k, value.to_owned())),
            );
        }
    }
    body.push(common::warning(k, words("message.database.database_upload_warning")));
    body.push(common::note(k, words("message.database.failure_record_hint")));
    body.push(common::actions([
        button(
            k,
            "database-log",
            &words("message.database.open_failure_log_folder"),
            ButtonVariant::Outline,
            database::open_log_folder,
        ),
        common::link(
            k,
            "database-issue",
            &words("message.database.create_github_issue"),
            ISSUES,
        ),
    ]));
    let mut footer = Vec::new();
    if left["noFreshStart"] != true {
        footer.push(fresh(k));
    }
    footer.push(button(
        k,
        "database-restart",
        &words("message.database.restart_app"),
        ButtonVariant::Neutral,
        crate::features::login::restart,
    ));
    footer.push(button(
        k,
        "database-retry",
        &words("common.action.retry"),
        ButtonVariant::Contrast,
        |s, _tx| database::run(s, true, true),
    ));
    Shown {
        title: "message.database.upgrade_failed_title",
        detail: words("service.database_upgrade_service.error.failed_upgrade_description"),
        body,
        footer,
    }
}

/// Asked for by name when nothing is wrong.
fn ready(_s: &State, k: &Kit, layer: &mut Vec<El>) {
    Frame {
        name: "database",
        title: crate::i18n::t("ui.maintenance.database", "Database"),
        detail: Some(crate::i18n::t(
            "ui.maintenance.database_ready",
            "The database is up to date",
        )),
        width: 420.0,
        body: Vec::new(),
        footer: Vec::new(),
        close: Some(&common::closes),
    }
    .build(k, layer);
}

/// Until the dialog is up, presses must not reach a page whose data is not
/// ready.
fn block(s: &State, layer: &mut Vec<El>) {
    if gate::database_held(s) {
        layer.push(
            el().key("maintenance-held")
                .a11y_hidden()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(|_: &mut State| {}),
        );
    }
}
