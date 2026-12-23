//! Made-up states that show each dialog with content, for looking at them
//! offline. Every dialog is marked as loaded, so none asks the host.

use std::time::Instant;

use rune::TextEdit;
use serde_json::json;

use super::changelog_model::{self, Release};
use super::database::Phase;
use super::notice::Notice;
use super::restore::Flow;
use super::sqlite::Category;
use super::{config, config_model, registry};
use crate::state::State;

#[cfg(test)]
const SCENES: [&str; 18] = [
    "backup",
    "restore",
    "updater",
    "data-dir",
    "data-dir-choice",
    "registry",
    "changelog",
    "config",
    "launch",
    "about",
    "licences",
    "upgrade",
    "legacy",
    "upgrade-failed",
    "newer",
    "cards",
    "sqlite",
    "refused",
];

fn open(s: &mut State, name: &str) {
    s.ui.open = Some(format!("maintenance:{name}"));
    s.features.maintenance.loaded = Some(name.to_owned());
}

pub fn demo(s: &mut State, name: &str) {
    match name {
        "backup" => backup(s),
        "restore" => restore(s),
        "updater" => updater(s),
        "data-dir" => data_dir(s),
        "data-dir-choice" => data_dir_choice(s),
        "registry" => saved_registry(s),
        "changelog" => changes(s),
        "config" => game_config(s),
        "launch" => launch(s),
        "about" => about(s, false),
        "licences" => about(s, true),
        "upgrade" => upgrade(s),
        "legacy" => s.features.maintenance.database.phase = Phase::AskLegacy,
        "upgrade-failed" => {
            let left = json!({
                "reason": "database disk image is malformed",
                "workDbPath": "/home/you/.config/VRCX-0/db-upgrade/VRCX-0.sqlite3",
                "fromVersion": 15, "toVersion": 18,
            });
            s.features.maintenance.database.log_path =
                "/home/you/.config/VRCX-0/logs/upgrade.log".into();
            s.features.maintenance.database.phase = Phase::Failed(left);
        }
        "newer" => s.features.maintenance.database.phase = Phase::NewerSchema(19, 18),
        "cards" => cards(s),
        "sqlite" => s.features.maintenance.alerts.open = Some(Category::Malformed),
        "refused" => {
            upgrade(s);
            s.features.maintenance.exit_refused = true;
        }
        _ => {}
    }
}

fn backup(s: &mut State) {
    open(s, "profile-backup");
    let data = &mut s.features.maintenance.backup;
    data.settings = Some(json!({
        "autoEnabled": true, "autoIntervalDays": 7, "autoRetainExtra": 2,
        "autoTargetDir": "/home/you/Backups/VRCX-0", "lastAutoAt": "2026-03-14T09:30:00Z",
    }));
    data.status = json!({ "state": "running", "kind": "manual", "phase": "package", "percent": 42 });
    data.rollback = Some(json!({ "count": 1, "cleanupAllowed": true }));
}

fn restore(s: &mut State) {
    backup(s);
    s.features.maintenance.restore.flow = Flow::Confirm(json!({
        "sourceFileName": "VRCX-0-2026-03-14.vrcx0backup",
        "stagedSha256": "0",
        "manifest": { "createdAt": "2026-03-14T09:30:00Z", "appVersion": "2.35.0", "dbVersion": 18 },
    }));
}

fn updater(s: &mut State) {
    open(s, "updater");
    let data = &mut s.features.maintenance.updater;
    data.release = Some(json!({
        "updaterType": "tauri", "canonicalVersion": "9.0.0", "displayVersion": "9.0.0",
    }));
    data.newer = true;
    data.download = json!({ "phase": "downloading", "version": "9.0.0", "percent": 63 });
}

fn dir_state() -> serde_json::Value {
    json!({
        "source": "persisted", "cliOverride": false, "pendingMigration": false,
        "currentDir": "/mnt/storage/VRCX-0", "persistedDir": "/mnt/storage/VRCX-0",
        "defaultDir": "/home/you/.config/VRCX-0",
        "cleanupPending": { "oldDir": "/home/you/.config/VRCX-0", "bytes": 734_003_200u64 },
    })
}

fn data_dir(s: &mut State) {
    open(s, "data-dir");
    s.features.maintenance.dir.state = Some(dir_state());
}

fn data_dir_choice(s: &mut State) {
    data_dir(s);
    let dir = &mut s.features.maintenance.dir;
    dir.mode = "migrate";
    dir.plan = Some(json!({
        "targetPath": "/mnt/games/VRCX-0", "targetState": "existingProfile",
        "requiredBytes": 734_003_200u64, "availableBytes": 52_000_000_000u64,
    }));
}

fn saved_registry(s: &mut State) {
    open(s, "registry-backup");
    registry::listed(
        s,
        Ok(json!([
            { "key": "a", "name": "Before reinstall", "date": "2026-01-08T18:20:00Z" },
            { "key": "b", "name": "Auto Backup", "date": "2026-03-01T07:00:00Z" },
        ])),
    );
    s.features.maintenance.registry.auto_backup = true;
    s.features.maintenance.registry.ask_restore = true;
}

fn changes(s: &mut State) {
    open(s, "changelog");
    let release = |version: &str, date: &str| {
        Some(Release {
            version: changelog_model::Version::parse(version)?,
            published_at: date.into(),
            body: "## New\n\n- Backups can run on their own.\n- The data folder can be moved.\n\n\
                   ## Fixed\n\n- A long group name no longer pushes the buttons out of view."
                .into(),
        })
    };
    s.features.maintenance.changelog.releases = [
        release("2.36.0", "2026-03-20T12:00:00Z"),
        release("2.35.0", "2026-02-11T12:00:00Z"),
    ]
    .into_iter()
    .flatten()
    .collect();
}

fn game_config(s: &mut State) {
    open(s, "vrchat-config");
    let form = &mut s.features.maintenance.config;
    if let Ok(parsed) = config_model::parse(r#"{"cache_size":40,"cache_expiry_delay":30}"#) {
        config::fill(form, parsed);
    }
    form.cache_bytes = Some(12_884_901_888);
}

fn launch(s: &mut State) {
    open(s, "launch-options");
    let data = &mut s.features.maintenance.launch;
    data.arguments = TextEdit::new("--fps=90 --enable-sdk-log-levels".to_owned());
    data.path = TextEdit::new("/games/VRChat/launch.exe".to_owned());
}

fn about(s: &mut State, licences: bool) {
    open(s, "notices");
    let data = &mut s.features.maintenance.about;
    data.contributors = Some(Ok((1..=12)
        .map(|i| json!({ "login": format!("contributor{i}"), "type": "User" }))
        .collect()));
    data.licences = licences;
    data.selected = "a".into();
    data.manifest = Some(Ok(json!({
        "noticeTexts": ["Permission is hereby granted, free of charge, to any person obtaining \
            a copy of this software and associated documentation files (the \"Software\"), to \
            deal in the Software without restriction."],
        "noticePath": "licenses/THIRD_PARTY_NOTICES.txt",
        "entries": [
            { "id": "a", "name": "alpha", "version": "1.4.0", "license": "MIT",
              "sourceLabel": "Rust dependency", "noticeTextIndexes": [0],
              "projectUrl": "https://example.invalid" },
            { "id": "b", "name": "beta-with-a-rather-long-package-name", "version": "0.2.1",
              "license": "Apache-2.0 OR MIT", "noticeTextIndexes": [0] },
        ],
    })));
}

fn upgrade(s: &mut State) {
    let data = &mut s.features.maintenance.database;
    data.phase = Phase::Running(true);
    data.stage = "applyUpgrade".into();
    data.done = 3;
    data.total = 7;
    data.timing.shown = Some(Instant::now());
    data.timing.detail = true;
}

fn cards(s: &mut State) {
    for card in [
        Notice::Rollback,
        Notice::Cleanup {
            old: "/home/you/.config/VRCX-0".into(),
            bytes: 734_003_200,
        },
        Notice::Changelog {
            version: "2.35.0".into(),
        },
        Notice::Update {
            version: "2.36.0".into(),
            ready: true,
        },
    ] {
        s.features.maintenance.notices.show(card);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_demo_draws_at_the_smallest_size() {
        for name in SCENES {
            let env = rune::Env::new(true, 1.0);
            let mut rt = rune::Runtime::new(State::default(), crate::view, (880.0, 560.0), env);
            rt.update(|s, _tx| demo(s, name));
            rt.frame(0.1);
            rt.frame(0.1);
        }
    }
}
