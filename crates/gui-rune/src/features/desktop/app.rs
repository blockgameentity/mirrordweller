//! Joining all of this to the window and the runtime.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rune::{App, Tx};
use vrcx_0_application_core::RuntimeVrchatAuthFailurePayload;
use vrcx_0_runtime_host_desktop::auth_failure;
use vrcx_0_runtime_host_desktop::notification::DesktopNotificationAction;

use super::{APP_ID, appmenu, autohide, badge, links, menu, mode, notify, shortcut, signals, tray, window};
use crate::backend::{Backend, Host};
use crate::state::State;

/// Takes the one-instance lock. False means another VRCX-0 has it and was told about
/// this launch, so this process should end.
pub fn claim_instance() -> bool {
    super::restart::await_predecessor();
    rune::url_schemes(["vrcx-0"]);
    rune::single_instance(APP_ID)
}

/// The window's own hooks, set before it opens.
pub fn configure(app: App<State>, backend: &Backend) -> App<State> {
    let app = app
        .on_close_request(mode::close_requested)
        .on_quit(mode::quit)
        .on_quit_request(mode::quit_requested)
        .on_reopen(reopened)
        .on_open_url(links::arrived)
        .on_focus(shortcut::focus_changed)
        .on_visibility(|s: &mut State, shown, _tx| crate::shell::shown(s, shown))
        .on_placement(window::placed)
        .on_window(window::attach);
    match backend.host() {
        Some(host) => window::restore(appmenu::configure(app, &mode::language(host)), host),
        None => app,
    }
}

/// Termination signals are handled from the start, upgrade included.
pub fn watch_signals(s: &State) {
    let (Some(host), Some(tasks)) = (s.backend.host(), s.backend.runtime_handle()) else {
        return;
    };
    let app = host.app().clone();
    signals::watch(tasks, move || app.update(mode::quit_signalled));
}

/// Everything that needs the state to exist: tray, shortcut and the refresh timer.
pub fn ready(s: &mut State, tx: &mut Tx) {
    let Some(host) = s.backend.host().cloned() else {
        return;
    };
    window::load(s);
    host.set_notification_desktop_notifier(Arc::new(notify::Notifier));
    host.add_authenticated_runtime_phase_observer(Arc::new(|snapshot| {
        menu::RECONNECTING.store(snapshot.realtime_interrupted(), Ordering::Relaxed);
    }));
    tray::create(s, host.app().clone());
    // Only ever reached with a running host: never offline, in a test or a snapshot.
    s.backend.blocking(
        "app__autostart_sync",
        crate::features::settings::sync_autostart,
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
    shortcut::load(s);
    autohide::start(s);
    start_minimized(s, &host, tx);
    if let Some(tasks) = s.backend.runtime_handle() {
        let app = host.app().clone();
        tasks.spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(1));
            loop {
                every.tick().await;
                app.update_if(tick);
            }
        });
    }
}

fn tick(s: &mut State, tx: &mut Tx) -> bool {
    let changed = window::sync(s, tx) | links::drain(s, tx) | shortcut::sync(s);
    badge::sync(s);
    autohide::sync(s);
    appmenu::sync(s);
    tray::refresh(s);
    changed
}

fn start_minimized(s: &mut State, host: &Host, tx: &mut Tx) {
    let wanted = host.launched_from_autostart()
        && host.storage_get("VRCX_StartAsMinimizedState").as_deref() == Some("true");
    if !wanted {
        return;
    }
    if tray::exists() && host.storage_get("VRCX_CloseToTray").as_deref() == Some("true") {
        mode::to_tray(s);
    } else {
        tx.minimize();
    }
}

/// The runtime reports that VRChat rejected the session.
pub fn auth_failed(host: &Arc<Host>, failure: &RuntimeVrchatAuthFailurePayload) {
    let current = auth_failure::is_actionable_runtime_auth_failure(failure)
        && auth_failure::runtime_auth_failure_matches_scope(&host.auth_scope_snapshot(), failure)
        && auth_failure::runtime_auth_failure_transport_matches(
            host.active_realtime_transport().as_ref(),
            failure.realtime_transport.as_ref(),
        );
    if !current {
        return;
    }
    let snapshot = host.backend_runtime_snapshot();
    if auth_failure::should_show_runtime_auth_failure_notification(&snapshot, failure.status_code) {
        let key = format!("{}\n{}", snapshot.auth_user_id.trim(), failure.reason);
        notify::auth_failure(host, &key);
    }
    if mode::is_background(host) {
        let (host, reason) = (Arc::clone(host), failure.reason.clone());
        tokio::spawn(async move {
            host.recover_background_auth_after_failure(reason).await;
        });
    }
}

/// Brings the window forward and opens what a notification or the widget points at.
pub fn show_and_activate(s: &mut State, action: &DesktopNotificationAction, tx: &mut Tx) {
    mode::show(s, tx);
    links::activate(s, action, tx);
}

/// Launched again, or the Dock icon was clicked: the window comes back, out of
/// background mode. Rune's own bringing forward still follows.
pub fn reopened(s: &mut State, _visible: bool, tx: &mut Tx) -> bool {
    mode::show(s, tx);
    false
}
