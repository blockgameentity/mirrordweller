//! Closing to the tray, background mode and its delay, and quitting.

use std::cell::Cell;
use std::time::Duration;

use rune::{CloseResponse, QuitResponse, Tx};
use vrcx_0_application_core::{BackendRuntimeMode, BackendRuntimePhase, GuiRuntimeMode};
use vrcx_0_i18n::{ShellKey, text};
use vrcx_0_runtime_host_desktop::auth_failure;

use super::{notify, tray, window};
use crate::backend::Host;
use crate::state::State;

thread_local! {
    /// Bumped to drop a delay that is still counting down.
    static DELAY: Cell<u64> = const { Cell::new(0) };
}

pub fn language(host: &Host) -> String {
    host.config_string("appLanguage", "en").to_ascii_lowercase()
}

pub fn is_background(host: &Host) -> bool {
    let snapshot = host.backend_runtime_snapshot();
    snapshot.mode == BackendRuntimeMode::Background && snapshot.phase == BackendRuntimePhase::Running
}

fn window_visible(host: &Host) -> bool {
    host.app().is_visible()
}

/// The window's close button.
pub fn close_requested(s: &mut State, _tx: &mut Tx) -> CloseResponse {
    window::save(s);
    let Some(host) = s.backend.host() else {
        return close_or_keep(s);
    };
    // Without a tray icon a hidden window could not be brought back.
    if !tray::exists() || host.storage_get("VRCX_CloseToTray").as_deref() != Some("true") {
        return close_or_keep(s);
    }
    to_tray(s);
    CloseResponse::Defer
}

/// Closing would quit, which work on the data must finish first.
fn close_or_keep(s: &mut State) -> CloseResponse {
    if crate::features::maintenance::may_exit(s) {
        CloseResponse::Close
    } else {
        CloseResponse::Defer
    }
}

/// The system asked the app to quit (macOS).
pub fn quit_requested(s: &mut State, _tx: &mut Tx) -> QuitResponse {
    if crate::features::maintenance::may_exit(s) {
        QuitResponse::Quit
    } else {
        QuitResponse::Defer
    }
}

/// SIGTERM or Ctrl-C: quits, or shows why it will not yet.
pub fn quit_signalled(s: &mut State, tx: &mut Tx) {
    if crate::features::maintenance::may_exit(s) {
        tx.quit();
    } else {
        show(s, tx);
    }
}

/// Hides the window and, if the user asked for it, goes on in background mode.
pub fn to_tray(s: &mut State) {
    let Some(host) = s.backend.host() else {
        return;
    };
    super::autohide::park(s, true);
    host.app().hide();
    if !host.config_bool("backgroundModeEnabled", false) || is_background(host) {
        return;
    }
    match delay_minutes(
        host.config_bool("backgroundModeDelayEnabled", false),
        &host.config_string("backgroundModeDelayMinutes", "60"),
    ) {
        Some(minutes) => arm(s, minutes),
        None => start_background(s),
    }
}

fn delay_minutes(enabled: bool, raw: &str) -> Option<u64> {
    enabled.then(|| raw.parse::<u64>().unwrap_or(60).clamp(10, 600))
}

pub fn cancel_delay() {
    DELAY.set(DELAY.get() + 1);
}

fn arm(s: &State, minutes: u64) {
    cancel_delay();
    let generation = DELAY.get();
    s.backend.call(
        "app__background_delay",
        move |_host| async move {
            tokio::time::sleep(Duration::from_secs(minutes * 60)).await;
            Ok::<_, String>(())
        },
        move |s, _result, _tx| {
            let ready = s.backend.host().is_some_and(|host| {
                let snapshot = host.backend_runtime_snapshot();
                !window_visible(host)
                    && snapshot.mode == BackendRuntimeMode::Foreground
                    && snapshot.phase == BackendRuntimePhase::Running
            });
            if generation == DELAY.get() && ready {
                start_background(s);
            }
        },
    );
}

/// Keeps the runtime working with the window out of the way.
pub fn start_background(s: &State) {
    s.backend.call(
        "app__background_mode_start",
        |host| async move {
            let started = host
                .start_gui_backend_runtime(GuiRuntimeMode::Background)
                .await;
            started.map(|_| ()).map_err(|error| {
                let snapshot = host.backend_runtime_snapshot();
                let message = error.to_string();
                if auth_failure::should_show_backend_start_auth_notification(&snapshot, &error) {
                    notify::auth_failure(&host, &message);
                }
                message
            })
        },
        |s, result, tx| {
            let Some(host) = s.backend.host().cloned() else {
                return;
            };
            match result {
                Ok(()) if is_background(&host) && !window_visible(&host) => {
                    s.ui.tray.unseen = false;
                    notify::background_started(&host);
                }
                Ok(()) => show(s, tx),
                Err(error) => s.ui.toasts.error(error),
            }
            tray::refresh(s);
        },
    );
}

/// Brings the window back, leaving background mode.
pub fn show(s: &mut State, _tx: &mut Tx) {
    cancel_delay();
    let Some(host) = s.backend.host() else {
        return;
    };
    if host.backend_runtime_snapshot().mode == BackendRuntimeMode::Background {
        host.set_gui_backend_runtime_mode(GuiRuntimeMode::Foreground);
    }
    super::autohide::park(s, false);
    host.app().open();
    s.ui.tray.unseen = false;
}

/// Runs on every way out: the tray goes, then the runtime stops and flushes.
pub fn quit(s: &mut State, _tx: &mut Tx) {
    cancel_delay();
    super::autohide::recover(s);
    window::save(s);
    tray::remove();
    let (Some(host), Some(tasks)) = (s.backend.host(), s.backend.runtime_handle()) else {
        return;
    };
    let _entered = tasks.enter();
    host.stop_for_application_exit("application-exit", || {
        tasks.block_on(async {
            let flush = async {
                host.shutdown_telemetry_flush().await;
                host.leave_feed_logger().await;
            };
            if tokio::time::timeout(Duration::from_secs(5), flush).await.is_err() {
                tracing::warn!("gave up flushing before exit");
            }
        });
    });
    let _ = host.storage_flush();
}

/// The title and body of the two notifications the window itself raises.
pub fn background_started_labels(language: &str) -> (String, String) {
    (
        text(language, ShellKey::NativeShellNotificationBackgroundModeStartedTitle),
        text(language, ShellKey::NativeShellNotificationBackgroundModeStartedBody),
    )
}

pub fn auth_failure_labels(language: &str) -> (String, String) {
    (
        text(language, ShellKey::NativeShellNotificationAuthFailureTitle),
        text(language, ShellKey::NativeShellNotificationAuthFailureBody),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_delay_is_clamped_and_optional() {
        assert_eq!(delay_minutes(false, "30"), None);
        assert_eq!(delay_minutes(true, "1"), Some(10));
        assert_eq!(delay_minutes(true, "9999"), Some(600));
        assert_eq!(delay_minutes(true, "soon"), Some(60));
    }
}
