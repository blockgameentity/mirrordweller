//! The global shortcut that shows and hides the window.

use std::cell::Cell;

use rune::{Shortcut, ShortcutError, ShortcutId, Tx};
use vrcx_0_runtime_host_desktop::tray_shortcut::{
    TrayShortcutBinding, TrayShortcutError, TrayShortcutWindowAction, TrayShortcutWindowState,
    tray_shortcut_window_action,
};

use super::{Recording, mode, tray};
use crate::state::{Route, State};
use crate::i18n;

const KEY: &str = "VRCX_TrayShortcut";

thread_local! {
    static ACTIVE: Cell<Option<ShortcutId>> = const { Cell::new(None) };
    static FOCUSED: Cell<bool> = const { Cell::new(false) };
}

pub fn focus_changed(_s: &mut State, focused: bool, _tx: &mut Tx) {
    FOCUSED.set(focused);
}

/// Registers `keys` (such as `Control+Alt+KeyV`) and remembers it; `None` removes it.
/// A shortcut the system refuses leaves the previous one in place.
pub fn set_tray_shortcut(s: &mut State, keys: Option<&str>, _tx: &mut Tx) {
    let Some(keys) = keys else {
        unregister(s);
        s.features.desktop.shortcut = None;
        if let Some(host) = s.backend.host() {
            host.storage_remove(KEY);
        }
        return;
    };
    let Some(binding) = binding(keys) else {
        s.ui.toasts.error(problem("invalid"));
        return;
    };
    match register(s, &binding) {
        Ok(()) => {
            if let (Some(host), Ok(json)) = (s.backend.host(), serde_json::to_string(&binding)) {
                host.storage_set(KEY.into(), json);
            }
            s.features.desktop.shortcut = Some(binding);
        }
        Err(error) => s.ui.toasts.error(problem(error)),
    }
}

/// Registers the stored shortcut at start-up.
pub fn load(s: &mut State) {
    let stored = s
        .backend
        .host()
        .and_then(|host| host.storage_get(KEY))
        .and_then(|json| serde_json::from_str::<TrayShortcutBinding>(&json).ok());
    let Some(binding) = stored else {
        return;
    };
    s.features.desktop.shortcut = Some(binding.clone());
    if let Err(error) = register(s, &binding) {
        tracing::warn!(error, "the stored shortcut could not be registered");
        s.ui.toasts.error(i18n::display("shortcuts.tray.startup_failed"));
    }
}

/// Whether the remembered shortcut is registered now.
pub fn active() -> bool {
    ACTIVE.get().is_some()
}

/// The text for `shortcuts.tray.error.<error>`.
pub fn problem(error: &str) -> String {
    i18n::display(&format!("shortcuts.tray.error.{error}"))
}

/// Registers the remembered shortcut again after it was released.
pub fn take_back(s: &mut State) {
    let Some(binding) = s.features.desktop.shortcut.clone() else {
        return;
    };
    if let Err(error) = register(s, &binding) {
        tracing::warn!(error, "the shortcut could not be taken back");
    }
}

/// Releases the shortcut while another is being recorded, so that pressing it reaches
/// the window.
pub fn start_recording(s: &mut State) {
    unregister(s);
    let binding = s.features.desktop.shortcut.clone();
    s.features.desktop.recording = Some(Recording {
        binding,
        error: None,
    });
}

/// Ends recording without a change and takes the current shortcut back.
pub fn stop_recording(s: &mut State) {
    if s.features.desktop.recording.take().is_none() {
        return;
    }
    take_back(s);
}

/// A dialog left behind by going elsewhere must not keep the shortcut released.
pub fn sync(s: &mut State) -> bool {
    let left = s.features.desktop.recording.is_some() && s.route != Route::Settings;
    if left {
        stop_recording(s);
    }
    left
}

/// What is wrong with `binding`, trying the system for one that another program holds.
pub fn check(s: &State, binding: &TrayShortcutBinding) -> Option<&'static str> {
    if let Err(error) = binding.validate() {
        return Some(match error {
            TrayShortcutError::Reserved => "reserved",
            _ => "invalid",
        });
    }
    let host = s.backend.host()?;
    let Some(shortcut) = accelerator(binding) else {
        return Some("invalid");
    };
    match host.app().register_shortcut(shortcut, toggle) {
        Ok(id) => {
            let _ = host.app().unregister_shortcut(id);
            None
        }
        Err(error) => Some(reason(&error)),
    }
}

fn reason(error: &ShortcutError) -> &'static str {
    match error {
        ShortcutError::Conflict => "inUse",
        ShortcutError::Unsupported => "unsupported",
        ShortcutError::InvalidAccelerator(_) => "invalid",
        _ => "unavailable",
    }
}

fn binding(keys: &str) -> Option<TrayShortcutBinding> {
    let mut binding = TrayShortcutBinding {
        control: false,
        alt: false,
        shift: false,
        key: String::new(),
    };
    for part in keys.split('+') {
        match part {
            "Control" | "Ctrl" => binding.control = true,
            "Alt" => binding.alt = true,
            "Shift" => binding.shift = true,
            key if binding.key.is_empty() => binding.key = key.to_string(),
            _ => return None,
        }
    }
    binding.validate().is_ok().then_some(binding)
}

fn accelerator(binding: &TrayShortcutBinding) -> Option<Shortcut> {
    let key = &binding.key;
    let key = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
        .unwrap_or(key);
    let mut parts = Vec::new();
    if binding.control {
        parts.push("ctrl");
    }
    if binding.alt {
        parts.push("alt");
    }
    if binding.shift {
        parts.push("shift");
    }
    parts.push(key);
    parts.join("+").parse().ok()
}

fn register(s: &State, binding: &TrayShortcutBinding) -> Result<(), &'static str> {
    let Some(host) = s.backend.host() else {
        return Ok(());
    };
    let shortcut = accelerator(binding).ok_or("invalid")?;
    let id = host
        .app()
        .register_shortcut(shortcut, toggle)
        .map_err(|error| reason(&error))?;
    let previous = ACTIVE.replace(Some(id)).filter(|previous| *previous != id);
    if let Some(previous) = previous {
        let _ = host.app().unregister_shortcut(previous);
    }
    Ok(())
}

fn unregister(s: &State) {
    if let (Some(id), Some(host)) = (ACTIVE.take(), s.backend.host()) {
        let _ = host.app().unregister_shortcut(id);
    }
}

fn toggle(s: &mut State, tx: &mut Tx) {
    let Some(host) = s.backend.host() else {
        return;
    };
    let visible = host.app().is_visible();
    let action = tray_shortcut_window_action(Some(TrayShortcutWindowState {
        visible,
        minimized: false,
        focused: FOCUSED.get(),
        edge_hidden: super::autohide::is_hidden(),
    }));
    match action {
        TrayShortcutWindowAction::Show => mode::show(s, tx),
        TrayShortcutWindowAction::Hide if tray::exists() => mode::to_tray(s),
        TrayShortcutWindowAction::Hide => tx.minimize(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_bindings_become_shortcuts() {
        for keys in ["Control+Alt+KeyV", "Control+Shift+Digit1", "Alt+Shift+F5"] {
            let binding = binding(keys).unwrap_or_else(|| panic!("{keys}"));
            assert!(accelerator(&binding).is_some(), "{keys}");
        }
        assert!(binding("KeyV").is_none());
        assert!(binding("Control+KeyA+KeyB").is_none());
    }
}
