//! The keyboard shortcuts that work everywhere in the window.

use std::time::Duration;

use rune::{Key, KeyEvent, Modifier, Tx, WheelEvent};

use super::{config, slice};
use crate::i18n;
use crate::shortcuts;
use crate::state::{Route, State};

/// Runs the global shortcut `ev` is bound to. `true` keeps it from the focused
/// control.
/// How long Ctrl is held before the sections show their numbers.
const HINT_DELAY: Duration = Duration::from_millis(160);
/// Trackpad travel that makes one zoom step.
const WHEEL_STEP: f32 = 50.0;

fn hide_hints(s: &mut State) {
    slice::edit(s, |sh| (sh.ctrl_held, sh.hints) = (false, false));
}

/// Ctrl going down or up on its own.
fn hold(s: &mut State, pressed: bool) {
    if !pressed || !s.signed_in {
        return hide_hints(s);
    }
    slice::edit(s, |sh| sh.ctrl_held = true);
    s.backend.call(
        "shell_shortcut_hints",
        |_host| async move {
            tokio::time::sleep(HINT_DELAY).await;
            Ok::<_, String>(())
        },
        |s, _result, _tx| slice::edit(s, |sh| sh.hints = sh.ctrl_held),
    );
}

/// Releasing Ctrl while something else has the focus.
pub(super) fn released(s: &mut State, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if let Key::Modifier { modifier: Modifier::ControlLeft | Modifier::ControlRight, .. } = ev.key {
        hide_hints(s);
    }
    false
}

fn toast_zoom(s: &mut State) {
    let value = format!("{}%", s.zoom_level);
    s.ui.toasts.info(i18n::display_with("app_menu.messages.zoom_level", &[("value", &value)]));
}

/// Ctrl+wheel zooms when the setting is on.
pub(super) fn wheel(s: &mut State, ev: WheelEvent, _tx: &mut Tx) -> bool {
    if !ev.mods.cmd || !slice::read(s, |sh| config::flag(sh, "ctrlWheelZoom", false)) {
        return false;
    }
    let travel = if ev.notch || !ev.precise {
        WHEEL_STEP.copysign(ev.dy)
    } else {
        slice::read(s, |sh| sh.wheel) + ev.dy
    };
    let step = travel.abs() >= WHEEL_STEP && ev.dy != 0.0;
    slice::edit(s, |sh| sh.wheel = if step { 0.0 } else { travel });
    if step {
        if travel > 0.0 {
            s.zoom_in();
        } else {
            s.zoom_out();
        }
        toast_zoom(s);
    }
    true
}

pub(super) fn handle(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if let Key::Modifier { modifier, pressed } = ev.key {
        if matches!(modifier, Modifier::ControlLeft | Modifier::ControlRight) {
            hold(s, pressed);
        }
        return false;
    }
    hide_hints(s);
    let Some(shortcut) = shortcuts::find(ev) else {
        return false;
    };
    if s.privacy_lock.phase.covering() {
        return shortcut.always_prevent_default;
    }
    match shortcut.id {
        "nav-position" | "settings" | "quick-search" | "direct-access" if !s.signed_in => false,
        "nav-position" => {
            let Key::Text(digit) = &ev.key else { return false };
            let position = digit.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1));
            position.is_some_and(|position| super::nav::jump(s, position, tx))
        }
        "settings" => {
            super::go(s, Route::Settings, tx);
            true
        }
        "collapse-nav" => {
            s.nav_collapsed = !s.nav_collapsed;
            true
        }
        "friends-sidebar" => {
            super::panel::toggle(s);
            true
        }
        "keyboard-shortcuts" => {
            s.shortcuts_open = !s.shortcuts_open;
            true
        }
        "theme-safe-mode" => {
            s.theme_safe_mode = !s.theme_safe_mode;
            s.ui.toasts.info(if s.theme_safe_mode {
                "Theme safe mode is on: community themes are ignored"
            } else {
                "Theme safe mode is off"
            });
            true
        }
        "quick-search" | "direct-access" => {
            s.toggle_quick_search();
            true
        }
        "zoom-in" | "zoom-in-plus" => {
            s.zoom_in();
            toast_zoom(s);
            true
        }
        "zoom-out" => {
            s.zoom_out();
            toast_zoom(s);
            true
        }
        "zoom-reset" => {
            s.zoom_level = crate::themes::DEFAULT_ZOOM_LEVEL;
            s.zoom = 1.0;
            toast_zoom(s);
            true
        }
        // Still swallowed, so a chord the web app reserved does nothing odd.
        _ => shortcut.always_prevent_default,
    }
}
