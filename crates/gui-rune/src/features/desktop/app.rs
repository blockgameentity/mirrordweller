//! Joining all of this to the window and the runtime.

use std::cell::Cell;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rune::{App, Tx};
use tokio::sync::Notify;
use vrcx_0_application_core::RuntimeVrchatAuthFailurePayload;
use vrcx_0_runtime_host_desktop::auth_failure;
use vrcx_0_runtime_host_desktop::notification::DesktopNotificationAction;

use super::{APP_ID, appmenu, autohide, badge, links, menu, mode, notify, shortcut, signals, tray, window};
use crate::backend::{Backend, Host};
use crate::state::{Route, State};

#[derive(Clone, Copy, PartialEq, Eq)]
struct HostDesktopKey {
    config_gen: u64,
    reconnecting: bool,
    background: bool,
    locked: bool,
    has_lock_user: bool,
    quiet: vrcx_0_runtime_host_desktop::notification::NotificationDoNotDisturbMode,
    isolation: bool,
    widget_supported: bool,
    widget_enabled: bool,
    widget_pinned: bool,
    widget_through: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct StateDesktopKey {
    always_on_top: bool,
    sidebar: bool,
    signed_in: bool,
    on_login: bool,
    on_settings: bool,
    unseen: usize,
    notified_len: usize,
    tray_unseen: bool,
    tray_revision: u64,
    recording: bool,
}

static DESKTOP_DIRTY: AtomicBool = AtomicBool::new(false);
static DESKTOP_WAKE: OnceLock<Arc<Notify>> = OnceLock::new();

thread_local! {
    static LAST_STATE_KEY: Cell<Option<StateDesktopKey>> = const { Cell::new(None) };
}

fn desktop_wake() -> &'static Arc<Notify> {
    DESKTOP_WAKE.get_or_init(|| Arc::new(Notify::new()))
}

fn host_desktop_key(host: &Host) -> HostDesktopKey {
    let lock = host.privacy_lock().snapshot();
    let widget = host.desktop_widget().snapshot();
    HostDesktopKey {
        config_gen: host.local_data().database().config_generation(),
        reconnecting: menu::RECONNECTING.load(Ordering::Relaxed),
        background: mode::is_background(host),
        locked: lock.locked,
        has_lock_user: !lock.user_id.is_empty(),
        quiet: host.notification_do_not_disturb_snapshot().mode,
        isolation: host.game_isolation_snapshot().enabled,
        widget_supported: widget.supported,
        widget_enabled: widget.enabled,
        widget_pinned: widget.pinned,
        widget_through: widget.click_through,
    }
}

fn state_desktop_key(s: &State) -> StateDesktopKey {
    StateDesktopKey {
        always_on_top: s.window_always_on_top,
        sidebar: s.window_sidebar_mode,
        signed_in: s.signed_in,
        on_login: s.route == Route::Login,
        on_settings: s.route == Route::Settings,
        unseen: s.notification_unseen,
        notified_len: s.notified_keys.len(),
        tray_unseen: s.ui.tray.unseen,
        tray_revision: s.ui.tray.revision,
        recording: s.features.desktop.recording.is_some(),
    }
}

/// Schedules an immediate desktop sync (window chrome, tray, badge, links, shortcut).
pub fn poke() {
    DESKTOP_DIRTY.store(true, Ordering::Release);
    if let Some(wake) = DESKTOP_WAKE.get() {
        wake.notify_one();
    }
}

/// Notices UI-side desktop state changes during rendering without waking while idle.
pub fn observe_state(s: &State) {
    let key = state_desktop_key(s);
    if LAST_STATE_KEY.replace(Some(key)) != Some(key) {
        poke();
    }
}

/// Applies tray icon/menu changes immediately on the UI thread.
pub fn refresh_tray(s: &State) {
    tray::refresh(s);
    LAST_STATE_KEY.set(Some(state_desktop_key(s)));
}

/// Takes the one-instance lock. False means another Mirrordweller has it and was told about
/// this launch, so this process should end.
pub fn claim_instance() -> bool {
    if vrcx_0_platform::mobile::IS_MOBILE {
        // The system only ever runs one, and hands links to it.
        return true;
    }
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
        let next = snapshot.realtime_interrupted();
        if menu::RECONNECTING.swap(next, Ordering::Relaxed) != next {
            poke();
        }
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
    tick(s, tx);
    if let Some(tasks) = s.backend.runtime_handle() {
        let app = host.app().clone();
        let wake = Arc::clone(desktop_wake());
        let mut last_host_key = Some(host_desktop_key(&host));
        tasks.spawn(async move {
            loop {
                let step = if host.app().is_visible() {
                    Duration::from_secs(2)
                } else {
                    Duration::from_secs(5)
                };
                tokio::select! {
                    _ = wake.notified() => {}
                    _ = tokio::time::sleep(step) => {}
                }
                let host_key = host_desktop_key(&host);
                let host_changed = last_host_key != Some(host_key);
                let dirty = DESKTOP_DIRTY.swap(false, Ordering::AcqRel);
                if host_changed || dirty {
                    last_host_key = Some(host_key);
                    app.update_if(tick);
                }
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
    LAST_STATE_KEY.set(Some(state_desktop_key(s)));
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
