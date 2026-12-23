//! The saved statuses, in the config row React used.

use rune::Tx;
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use super::host::{load, say};
use super::model::{self, PRESET_LIMIT, PRESETS_KEY, Preset};
use crate::i18n;
use crate::state::State;

pub(super) fn fetch(s: &mut State) {
    load(
        s,
        "app__config_list_values",
        |host| async move {
            let rows = host.local_data().config_list_values().map_err(say)?;
            let key = resolve_config_key(PRESETS_KEY);
            Ok(rows.into_iter().find(|row| row.key == key).map(|row| row.value).unwrap_or_default())
        },
        |s, result: Result<String, String>, _tx| match result {
            Ok(raw) => s.features.selfprofile.presets = model::parse_presets(&raw),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Writes the list, and puts the old one back if that fails.
fn store(s: &mut State, presets: Vec<Preset>, done: Option<String>, failed: &'static str) {
    let previous = std::mem::replace(&mut s.features.selfprofile.presets, presets);
    let value = model::presets_json(&s.features.selfprofile.presets);
    let key = resolve_config_key(PRESETS_KEY);
    s.backend.call(
        "app__config_set_values",
        move |host| async move { host.config_set_values(vec![ConfigWriteEntry { key, value }]) },
        move |s, result, tx| match result {
            Ok(_) => {
                shell_presets_changed(s, tx);
                if let Some(done) = done {
                    s.ui.toasts.success(done);
                }
            }
            Err(error) => {
                s.features.selfprofile.presets = previous;
                s.ui.toasts.error(format!("{}: {error}", i18n::display(failed)));
            }
        },
    );
}

/// Keeps the status being drafted.
pub(super) fn save(s: &mut State) {
    let draft = &s.features.selfprofile.status;
    let status = model::normalize_status(&draft.status);
    if status.is_empty() {
        s.ui.toasts.error(i18n::display("dialog.user.label.please_choose_a_valid_social_status"));
        return;
    }
    let preset = Preset {
        status: status.to_owned(),
        text: Some(model::clip(&draft.text.text, model::STATUS_TEXT_LIMIT)),
    };
    let mut presets = s.features.selfprofile.presets.clone();
    let same = |other: &Preset| {
        other.status == preset.status
            && other.text.as_deref().unwrap_or_default() == preset.text.as_deref().unwrap_or_default()
    };
    if presets.iter().any(same) {
        s.ui.toasts.info(i18n::display("dialog.user.label.status_preset_already_exists"));
        return;
    }
    if presets.len() >= PRESET_LIMIT {
        s.ui.toasts.info(i18n::display_with(
            "dialog.user.dynamic.status_presets_are_limited_to_value",
            &[("value", &PRESET_LIMIT.to_string())],
        ));
        return;
    }
    presets.push(preset);
    let done = i18n::display("dialog.user.success.status_preset_saved");
    store(s, presets, Some(done), "dialog.user.toast.failed_to_save_status_preset");
}

pub(super) fn remove(s: &mut State, index: usize) {
    let mut presets = s.features.selfprofile.presets.clone();
    if index < presets.len() {
        presets.remove(index);
        store(s, presets, None, "dialog.user.toast.failed_to_remove_status_preset");
    }
}

/// The shell keeps its own copy of the presets for the dock's menu.
fn shell_presets_changed(s: &mut State, tx: &mut Tx) {
    crate::shell::config::reload_presets(s, tx);
}
