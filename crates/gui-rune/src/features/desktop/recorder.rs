//! The tray shortcut row of the settings page and the dialog that records a new one.

use rune::{El, Key, KeyEvent, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};
use vrcx_0_runtime_host_desktop::tray_shortcut::TrayShortcutBinding;

use super::shortcut;
use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;

/// The row, with the label the settings manifest gives it.
pub fn tray_shortcut_row(s: &State, k: &Kit, id: &str) -> El {
    let current = &s.features.desktop.shortcut;
    let inactive = current.is_some() && !shortcut::active();
    let label = current
        .as_ref()
        .map_or_else(|| i18n::display("shortcuts.tray.unset"), shown);
    let mut controls = vec![rows::button(k, "tray-shortcut", &label, |s, _tx| {
        shortcut::start_recording(s);
    })];
    if current.is_some() {
        controls.push(rows::button(
            k,
            "tray-shortcut-clear",
            &i18n::display("common.actions.clear"),
            |s, tx| shortcut::set_tray_shortcut(s, None, tx),
        ));
    }
    if inactive {
        controls.push(rows::button(
            k,
            "tray-shortcut-retry",
            &i18n::display("common.action.retry"),
            |s, tx| {
                let keys = s.features.desktop.shortcut.as_ref().map(TrayShortcutBinding::accelerator);
                if let Some(keys) = keys {
                    shortcut::set_tray_shortcut(s, Some(&keys), tx);
                }
            },
        ));
        controls.push(rows::note(k, &i18n::display("shortcuts.tray.inactive")));
    }
    let detail = format!(
        "{}\n{}",
        i18n::display("shortcuts.tray.description"),
        i18n::display("shortcuts.tray.background_hint"),
    );
    let title = i18n::display("shortcuts.tray.title");
    rows::line(k, s, id, &title, Some(&detail), rows::controls(controls))
}

/// The recording dialog, while one is open.
pub fn tray_shortcut_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(recording) = &s.features.desktop.recording else {
        return;
    };
    let value = recording
        .binding
        .as_ref()
        .map_or_else(|| i18n::display("shortcuts.tray.record"), shown);
    let field = row()
        .key("tray-shortcut-keys")
        .w_full()
        .px(12.0)
        .py(10.0)
        .radius(8.0)
        .fill(k.c.hover)
        .focusable(true)
        .autofocus()
        .on_key(|s: &mut State, event, _tx| record(s, event))
        .child(text(value).font(k.ty.ui).color(k.c.text_base));
    let saveable = recording.binding.is_some() && recording.error.is_none();
    let buttons = row()
        .gap(8.0)
        .justify_end()
        .child(rows::button(
            k,
            "tray-shortcut-cancel",
            &i18n::display("common.actions.cancel"),
            |s, _tx| shortcut::stop_recording(s),
        ))
        .child(
            Button::new(i18n::display("common.actions.save"))
                .variant(ButtonVariant::Contrast)
                .disabled(!saveable)
                .on_press_tx(|s: &mut State, tx| {
                    let keys = s
                        .features
                        .desktop
                        .recording
                        .take()
                        .and_then(|recording| recording.binding);
                    let Some(keys) = keys else {
                        return;
                    };
                    shortcut::set_tray_shortcut(s, Some(&keys.accelerator()), tx);
                    // A refused one leaves the previous shortcut, which was released.
                    if !shortcut::active() {
                        shortcut::take_back(s);
                    }
                })
                .build(k)
                .key("tray-shortcut-save"),
        );
    let body = col()
        .key("tray-shortcut-body")
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(10.0)
        .child(rows::note(k, &i18n::display("shortcuts.tray.record_description")))
        .child(field)
        .children(
            recording
                .error
                .map(|error| text(shortcut::problem(error)).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap()),
        )
        .child(buttons);
    Dialog::new(
        "tray-shortcut-dialog".to_owned(),
        i18n::display("shortcuts.tray.configure"),
    )
    .open(true)
    .width(420.0)
    .fit()
    .child(body)
    .on_close(shortcut::stop_recording)
    .build(k, layer);
}

fn record(s: &mut State, event: &KeyEvent) -> bool {
    let Some(binding) = pressed(event) else {
        return false;
    };
    let error = shortcut::check(s, &binding);
    if let Some(recording) = &mut s.features.desktop.recording {
        recording.binding = Some(binding);
        recording.error = error;
    }
    true
}

/// The binding a key press stands for. Keys that cannot be part of one are left to the
/// dialog (Escape, Tab).
fn pressed(event: &KeyEvent) -> Option<TrayShortcutBinding> {
    let mods = event.mods;
    let key = match &event.key {
        Key::Command(c) => named(*c)?,
        Key::Text(words) => {
            let mut letters = words.chars();
            let first = letters.next()?;
            if letters.next().is_some() {
                return None;
            }
            named(first)?
        }
        Key::Function(number) => format!("F{number}"),
        _ => return None,
    };
    (!mods.logo || cfg!(target_os = "macos")).then_some(TrayShortcutBinding {
        control: mods.ctrl,
        alt: mods.alt,
        shift: mods.shift,
        key,
    })
}

fn named(c: char) -> Option<String> {
    match c {
        'a'..='z' | 'A'..='Z' => Some(format!("Key{}", c.to_ascii_uppercase())),
        '0'..='9' => Some(format!("Digit{c}")),
        ' ' => Some("Space".to_owned()),
        _ => None,
    }
}

/// `Ctrl + Alt + V`, as the React settings showed it.
fn shown(binding: &TrayShortcutBinding) -> String {
    let key = &binding.key;
    let key = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
        .unwrap_or(key);
    [
        binding.control.then_some("Ctrl"),
        binding.alt.then_some("Alt"),
        binding.shift.then_some("Shift"),
        Some(key),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" + ")
}

/// The tray shortcut as it is shown, and whether the system took it.
pub fn tray_binding(s: &State) -> Option<(String, bool)> {
    let binding = s.features.desktop.shortcut.as_ref()?;
    Some((shown(binding), shortcut::active()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    #[test]
    fn a_key_press_becomes_a_binding() {
        let mods = Mods {
            ctrl: true,
            cmd: true,
            alt: true,
            ..Mods::default()
        };
        let event = |key| KeyEvent { key, mods };
        let binding = pressed(&event(Key::Command('v'))).unwrap();
        assert_eq!(binding.accelerator(), "Control+Alt+KeyV");
        assert_eq!(shown(&binding), "Ctrl + Alt + V");
        assert_eq!(pressed(&event(Key::Function(5))).unwrap().key, "F5");
        assert_eq!(pressed(&event(Key::Text("1".into()))).unwrap().key, "Digit1");
        assert!(pressed(&event(Key::Right)).is_none());
    }
}
