use serde_json::{Value, json};

use super::database::Phase;
use super::notice::Notice;
use super::{
    about, config_model, database, launch, registry, restore, updater,
};
use crate::state::State;

const SIZE: (f32, f32) = (1100.0, 760.0);

/// Runs `f`, then draws the whole window with what it left behind.
fn run(f: impl FnOnce(&mut State, &mut rune::Tx) + 'static) -> State {
    let mut rt = rune::Runtime::new(State::default(), crate::view, SIZE, rune::Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    for _ in 0..3 {
        rt.frame(0.1);
    }
    rt.update(|_, _| {});
    rt.state.clone()
}

#[test]
fn every_dialog_opens_draws_and_asks_for_its_data() {
    for (name, call) in [
        ("profile-backup", "app__profile_backup_get_settings"),
        ("updater", "app__app_update_check_run"),
        ("data-dir", "appGetAppDataDirState"),
        ("registry-backup", "app__registry_backup_list"),
        ("changelog", "app__external_api_github_releases_get"),
        ("vrchat-config", "app__read_config_file_safe"),
        ("launch-options", "appConfigListValues"),
        ("notices", "app__external_api_github_contributors_get"),
        ("database", "app__database_upgrade_preflight"),
    ] {
        let s = run(move |s, tx| super::open(s, name, tx));
        assert_eq!(s.ui.open.as_deref(), Some(format!("maintenance:{name}").as_str()));
        // A build with updates off must not even ask.
        let asks = name != "updater" || !crate::release::updates_off();
        assert_eq!(s.backend.calls().contains(&call), asks, "{name}: {:?}", s.backend.calls());
    }
}

#[test]
fn a_dialog_named_only_by_its_string_still_loads() {
    let s = run(|s, _tx| s.ui.open = Some("maintenance:data-dir".into()));
    assert_eq!(s.features.maintenance.loaded.as_deref(), Some("data-dir"));
}

#[test]
fn filled_dialogs_and_cards_draw() {
    run(|s, tx| {
        super::open(s, "registry-backup", tx);
        registry::listed(
            s,
            Ok(json!([
                { "key": "a", "name": "Older", "date": "2026-01-01T00:00:00Z" },
                { "key": "b", "name": "Newer", "date": "2026-02-01T00:00:00Z" },
            ])),
        );
        assert_eq!(s.features.maintenance.registry.selected, "b");
        registry::ask_name(s, tx);
    });
    run(|s, tx| {
        super::open(s, "vrchat-config", tx);
        let config = config_model::parse(r#"{"cache_size": 40}"#).unwrap();
        super::config::fill(&mut s.features.maintenance.config, config);
        s.features.maintenance.config.loading = false;
        s.features.maintenance.config.moving = Some("{}".into());
    });
    run(|s, tx| {
        super::open(s, "notices", tx);
        s.features.maintenance.about.licences = true;
        s.features.maintenance.about.manifest = Some(Ok(manifest()));
        s.features.maintenance.about.selected = "a".into();
    });
    run(|s, _tx| {
        for card in [
            Notice::Rollback,
            Notice::Cleanup { old: "/tmp/old".into(), bytes: 2048 },
            Notice::Changelog { version: "2.35.0".into() },
            Notice::Update { version: "2.36.0".into(), ready: true },
        ] {
            s.features.maintenance.notices.show(card);
        }
    });
}

#[test]
fn every_upgrade_phase_draws_and_blocks_only_while_working() {
    for phase in [
        Phase::Running(true),
        Phase::Restarting,
        Phase::AskLegacy,
        Phase::LegacyRunning,
        Phase::NewerSchema(3, 2),
        Phase::Failed(json!({ "reason": "boom", "workDbPath": "/tmp/work.db" })),
    ] {
        let busy = matches!(phase, Phase::Running(_) | Phase::Restarting);
        let s = run(move |s, _tx| s.features.maintenance.database.phase = phase);
        assert_eq!(super::critical_task(&s), busy);
    }
}

#[test]
fn preflight_decides_what_happens_next() {
    let legacy = json!({ "available": true });
    let s = run(move |s, tx| {
        database::preflighted(s, &json!({ "status": "current" }), &legacy, tx);
    });
    assert_eq!(s.features.maintenance.database.phase, Phase::AskLegacy);

    let none = json!({ "available": false });
    let s = run(move |s, tx| {
        database::preflighted(s, &json!({ "status": "upgradeRequired" }), &none, tx);
    });
    assert_eq!(s.features.maintenance.database.phase, Phase::Running(true));
    assert!(s.backend.calls().contains(&"app__database_upgrade_run"));

    let s = run(|s, tx| {
        database::finished(s, &json!({ "status": "failed", "error": "no" }), tx);
    });
    let Phase::Failed(left) = &s.features.maintenance.database.phase else {
        panic!("expected a failure")
    };
    // Without a preserved upgrade there is nothing to start over from.
    assert_eq!(left["noFreshStart"], true);
}

#[test]
fn only_newer_self_installing_releases_are_upgrade_targets() {
    let release = |version: &str, kind: &str| json!({ "canonicalVersion": version, "updaterType": kind });
    let releases = [release("2.36.0", "tauri"), release("2.37.0", "manual")];
    assert_eq!(database::upgrade_target(&releases, "2.35.0").as_deref(), Some("2.36.0"));
    assert_eq!(database::upgrade_target(&releases, "2.36.0"), None);
    assert_eq!(database::snake("applyUpgrade"), "apply_upgrade");
}

#[test]
fn the_update_card_waits_for_the_download() {
    let s = run(|s, _tx| {
        let release = json!({ "updaterType": "tauri", "canonicalVersion": "9.0.0" });
        updater::apply_status(s, &json!({ "hasAvailableUpdate": true, "release": release }));
        assert!(s.features.maintenance.notices.list.is_empty());
        updater::apply_download(s, &json!({ "phase": "downloaded", "version": "9.0.0" }));
    });
    let ready = Notice::Update { version: "9.0.0".into(), ready: true };
    assert_eq!(s.features.maintenance.notices.list, [ready]);
}

#[test]
fn a_dismissed_restore_prompt_stays_quiet_until_needed() {
    let s = run(|s, _tx| registry::offer_restore(s, &json!({ "restorePromptNeeded": false })));
    assert!(s.ui.confirm.is_none());
    let s = run(|s, _tx| {
        let outcome = json!({ "restorePromptNeeded": true, "restorePromptBackupDate": "x" });
        registry::offer_restore(s, &outcome);
    });
    assert!(s.ui.confirm.is_some());
    assert_eq!(s.backend.calls(), ["app__registry_backup_restore_prompt_acknowledge"]);
}

#[test]
fn restoring_validates_before_it_asks() {
    let s = run(|s, _tx| restore::validated(s, Ok(Value::Null)));
    assert!(!super::critical_task(&s));
}

#[test]
fn launch_options_are_tidied_and_the_wrong_program_refused() {
    let cleaned = launch::cleaned("  --fps=90 \n --x  ", " /games/launch.exe ").unwrap();
    assert_eq!(cleaned, ("--fps=90 --x".into(), "/games/launch.exe".into()));
    assert!(launch::cleaned("", "/games/VRChat.exe").is_err());
}

#[test]
fn the_game_config_keeps_only_what_differs_from_the_defaults() {
    let mut config = config_model::parse(
        r#"{"cache_size":"40","disableRichPresence":false,"cache_directory":"","extra":[1]}"#,
    )
    .unwrap();
    config_model::set_resolution(&mut config, "camera_res", "3840x2160 (4K)");
    assert_eq!(config_model::resolution(&config, "camera_res"), "3840x2160 (4K)");
    let written: Value = serde_json::from_str(&config_model::serialize(&config).unwrap()).unwrap();
    let expected = json!({
        "cache_size": 40, "camera_res_width": 3840, "camera_res_height": 2160, "extra": [1]
    });
    assert_eq!(written, expected);
    assert_eq!(config_model::sweep_limit_gb(&config), 40);
    assert!(config_model::parse("[]").is_err());
}

fn manifest() -> Value {
    json!({
        "noticeTexts": ["first", "second"],
        "noticePath": "licenses/NOTICES.txt",
        "entries": [{
            "id": "a", "name": "alpha", "version": "1", "license": "MIT",
            "noticeTextIndexes": [0, 1], "projectUrl": "https://example.invalid"
        }]
    })
}

#[test]
fn licences_are_read_from_beside_the_program_and_searched() {
    let folder = tempfile::tempdir().unwrap();
    assert!(about::read_manifest(folder.path()).is_err());
    std::fs::create_dir(folder.path().join("licenses")).unwrap();
    let path = folder.path().join("licenses/third-party-licenses.json");
    std::fs::write(path, manifest().to_string()).unwrap();
    let read = about::read_manifest(folder.path()).unwrap();
    assert_eq!(about::matching(&read, "MIT").len(), 1);
    assert!(about::matching(&read, "zlib").is_empty());
    assert_eq!(about::notice_text(&read, &read["entries"][0]), "first\n\nsecond");
}

#[test]
fn bots_are_not_contributors() {
    let people = about::people(&json!([
        { "login": "a", "type": "User" },
        { "login": "b[bot]", "type": "User" },
        { "login": "c", "type": "Bot" },
        { "login": "fossabot", "type": "User" },
    ]));
    assert_eq!(people.len(), 1);
}

/// The top bar and Settings only name the dialog.
#[test]
fn every_name_loads_when_only_the_string_is_set() {
    for name in [
        "profile-backup",
        "updater",
        "data-dir",
        "registry-backup",
        "changelog",
        "vrchat-config",
        "launch-options",
        "notices",
    ] {
        let s = run(move |s, _tx| s.ui.open = Some(format!("maintenance:{name}")));
        assert_eq!(s.features.maintenance.loaded.as_deref(), Some(name), "{name}");
    }
}
