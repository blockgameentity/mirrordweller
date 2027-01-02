//! Nothing writes before the database is ready, and nothing closes the app while
//! it is being worked on.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rune::Tx;
use serde_json::{Value, json};
use vrcx_0_host_desktop::host_capabilities::{HostCapability, require_host_capability};

use super::database::{self, Phase};
use super::sqlite::{Alerts, Category};
use super::upgrade_timing::{self, MIN_VISIBLE};
use crate::state::State;

const SIGN_IN: &str = "vrchat_auth_saved_snapshot_get";

fn with(f: impl FnOnce(&mut State, &mut Tx) + 'static) -> State {
    let env = rune::Env::new(true, 1.0);
    let mut rt = rune::Runtime::new(State::default(), crate::view, (1100.0, 760.0), env);
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.frame(0.1);
    rt.state.clone()
}

fn sign_ins(s: &State) -> usize {
    s.backend.calls().iter().filter(|c| **c == SIGN_IN).count()
}

fn boot(s: &mut State, tx: &mut Tx, usable: bool) {
    if usable {
        crate::features::login::start(s, tx);
    }
}

fn preflight(s: &mut State, status: &str, tx: &mut Tx) {
    let legacy = json!({ "available": false });
    database::preflighted(s, &json!({ "status": status }), &legacy, tx);
}

#[test]
fn signing_in_waits_for_the_upgrade_and_then_happens_once() {
    let s = with(|s, tx| {
        super::after_database(s, boot);
        crate::features::login::start(s, tx);
        assert_eq!(sign_ins(s), 0, "while the database is being checked");

        preflight(s, "upgradeRequired", tx);
        assert_eq!(s.features.maintenance.database.phase, Phase::Running(true));
        crate::features::login::start(s, tx);
        assert_eq!(sign_ins(s), 0, "while it upgrades");

        database::finished(s, &json!({ "status": "upgraded" }), tx);
        assert_eq!(sign_ins(s), 1);
        database::finished(s, &json!({ "status": "current" }), tx);
    });
    assert_eq!(sign_ins(&s), 1);
    assert!(!super::database_held(&s));
}

#[test]
fn an_unusable_database_never_signs_in_until_a_retry_succeeds() {
    static REFUSED: AtomicUsize = AtomicUsize::new(0);
    fn counting(s: &mut State, tx: &mut Tx, usable: bool) {
        if !usable {
            REFUSED.fetch_add(1, Ordering::SeqCst);
        }
        boot(s, tx, usable);
    }
    let s = with(|s, tx| {
        super::after_database(s, counting);
        preflight(s, "upgradeRequired", tx);
        let failed = json!({ "status": "failed", "error": "database disk image is malformed" });
        database::finished(s, &failed, tx);
        database::finished(s, &failed, tx);
        crate::features::login::start(s, tx);
        assert_eq!(sign_ins(s), 0);
        assert!(super::database_held(s));
        assert_eq!(s.features.maintenance.alerts.open, Some(Category::Malformed));
        database::finished(s, &json!({ "status": "upgraded" }), tx);
    });
    assert_eq!(REFUSED.load(Ordering::SeqCst), 1);
    assert_eq!(sign_ins(&s), 1);
}

#[test]
fn leaving_is_refused_while_the_data_is_being_worked_on() {
    for phase in [Phase::Running(true), Phase::Restarting] {
        let s = with(move |s, tx| {
            s.features.maintenance.database.phase = phase;
            assert!(!super::may_exit(s));
            // Settings' restart and the updater go the same way.
            crate::features::login::restart(s, tx);
        });
        assert!(s.features.maintenance.exit_refused);
        assert!(!s.backend.calls().contains(&"app_restart_application"));
        assert_eq!(super::critical_tasks(&s).len(), 1);
    }
    let s = with(|s, tx| {
        assert!(super::may_exit(s));
        crate::features::login::restart(s, tx);
    });
    assert!(s.backend.calls().contains(&"app_restart_application"));
}

#[test]
fn database_errors_are_told_apart_and_not_repeated_within_a_minute() {
    for (message, category) in [
        ("error: database disk image is malformed", Some(Category::Malformed)),
        ("Database or disk is full", Some(Category::DiskFull)),
        ("database is locked", Some(Category::Locked)),
        ("attempt to write a readonly database", Some(Category::Locked)),
        ("disk I/O error", Some(Category::Io)),
        ("network unreachable", None),
    ] {
        assert_eq!(Category::of(message), category, "{message}");
    }
    let start = Instant::now();
    let mut alerts = Alerts::default();
    alerts.raise(Category::Io, start);
    alerts.open = None;
    alerts.raise(Category::Io, start + Duration::from_secs(59));
    assert_eq!(alerts.open, None);
    alerts.raise(Category::Locked, start + Duration::from_secs(59));
    assert_eq!(alerts.open, Some(Category::Locked));
    alerts.open = None;
    alerts.raise(Category::Io, start + Duration::from_secs(61));
    assert_eq!(alerts.open, Some(Category::Io));
}

#[test]
fn the_upgrade_dialog_waits_and_then_stays_long_enough_to_read() {
    let s = with(|s, _tx| database::run(s, true, false));
    assert!(s.features.maintenance.database.timing.shown.is_none());
    let now = Instant::now();
    assert_eq!(upgrade_timing::remaining(None, now), None);
    assert_eq!(upgrade_timing::remaining(Some(now), now), Some(MIN_VISIBLE));
    assert_eq!(upgrade_timing::remaining(Some(now), now + MIN_VISIBLE), None);
    let s = with(|s, _tx| {
        database::run(s, true, false);
        upgrade_timing::appear(s, 1);
        upgrade_timing::reveal(s, 1);
    });
    assert!(s.features.maintenance.database.timing.shown.is_some());
    assert!(s.features.maintenance.database.timing.detail);
}

#[test]
fn the_registry_is_checked_again_after_an_app_update() {
    let s = with(|s, tx| {
        let payload: Value = json!({});
        let event = crate::backend::events::Event {
            name: "appUpdateStatus".into(),
            payload,
        };
        (super::FEATURE.on_event)(s, &event, tx);
    });
    let calls = s.backend.calls();
    // Only where VRChat is installed is there a registry to check.
    let installed = require_host_capability(HostCapability::RegistryPrefs).is_ok();
    assert_eq!(calls.iter().any(|c| c.contains("registry")), installed, "{calls:?}");
}
