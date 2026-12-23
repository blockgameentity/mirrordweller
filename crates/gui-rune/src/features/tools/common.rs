//! What the tools pages share: config rows and a few drawing helpers.

use std::collections::HashMap;

use rune::{El, Tx};
use rune_kit::{Kit, Switch};
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use crate::state::State;

/// Every config row, by database key, landing back on the UI thread.
pub fn read_config(
    s: &State,
    land: impl FnOnce(&mut State, HashMap<String, String>, &mut Tx) + Send + 'static,
) {
    s.backend.blocking(
        "config_list_values",
        |host| {
            host.local_data().config_list_values().map(|rows| {
                rows.into_iter().map(|row| (row.key, row.value)).collect::<HashMap<_, _>>()
            })
        },
        move |s, result, tx| match result {
            Ok(rows) => land(s, rows, tx),
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                crate::i18n::t("ui.tools.settings_read_failed", "Settings could not be read")
            )),
        },
    );
}

/// The row `name` in the answer of [`read_config`].
pub fn stored<'a>(rows: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    rows.get(&resolve_config_key(name)).map(String::as_str)
}

/// Stores one preference under the key React used.
pub fn write_config(s: &State, name: &str, value: impl Into<String>) {
    let entry = ConfigWriteEntry { key: resolve_config_key(name), value: value.into() };
    s.backend.send("config_set_values", move |host| async move {
        host.config_set_values(vec![entry])
    });
}

/// A bare switch with an accessible name.
#[must_use]
pub fn switch(
    k: &Kit,
    key: &str,
    label: &str,
    on: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Switch::new(on)
        .label(label.to_owned())
        .hide_label()
        .build(k)
        .key(key.to_owned())
        .on_press_tx(press)
}

/// Puts the entry at `from` where the one at `to` is; false when nothing moves.
pub fn moved<T>(list: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= list.len() || to >= list.len() || from == to {
        return false;
    }
    let entry = list.remove(from);
    list.insert(to, entry);
    true
}
