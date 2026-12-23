//! Writing preferences: optimistic, rolled back with a toast when the host
//! refuses.

use rune::Tx;
use vrcx_0_contracts::ConfigWriteEntry;

use super::{hydrate, prefs};
use crate::backend::Host;
use crate::state::State;

/// The name the tests and logs see for a config write.
pub const CONFIG_WRITE: &str = "appConfigSetValues";
pub const STORAGE_WRITE: &str = "storageSet";

pub fn save(s: &mut State, name: &str, value: impl Into<String>) {
    save_many(s, vec![(name.to_owned(), value.into())]);
}

pub fn save_many(s: &mut State, entries: Vec<(String, String)>) {
    save_then(s, entries, |_, _| {});
}

/// Writes `entries` in one call per store, then runs `then` once they are on disk.
pub fn save_then(
    s: &mut State,
    entries: Vec<(String, String)>,
    then: impl FnOnce(&mut State, &mut Tx) + Send + 'static,
) {
    let mut previous = Vec::new();
    for (name, value) in &entries {
        previous.push((name.clone(), s.features.settings.prefs.put(name, value.clone())));
    }
    hydrate::apply(s);
    let name = if entries.iter().all(|(name, _)| prefs::in_storage(name)) {
        STORAGE_WRITE
    } else {
        CONFIG_WRITE
    };
    s.backend.blocking(
        name,
        move |host| write(host, entries),
        move |s, result, tx| match result {
            Ok(()) => then(s, tx),
            Err(error) => {
                for (name, value) in previous {
                    s.features.settings.prefs.restore(&name, value);
                }
                hydrate::apply(s);
                super::text::sync(s);
                s.ui.toasts.error(error);
            }
        },
    );
}

fn write(host: &Host, entries: Vec<(String, String)>) -> Result<(), String> {
    let mut config = Vec::new();
    let mut stored = false;
    for (name, value) in entries {
        if prefs::in_storage(&name) {
            host.storage_set(name, value);
            stored = true;
        } else {
            config.push(ConfigWriteEntry { key: prefs::config_key(&name), value });
        }
    }
    if stored {
        host.storage_flush().map_err(|error| error.to_string())?;
    }
    if config.is_empty() {
        return Ok(());
    }
    host.config_set_values(config).map_err(|error| error.to_string())
}
