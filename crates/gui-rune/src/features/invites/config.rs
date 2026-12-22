//! The config rows these dialogs read and write, under React's keys.

use std::collections::HashMap;

use vrcx_0_contracts::{resolve_config_key, ConfigWriteEntry};

use crate::backend::Host;
use crate::state::State;

pub(crate) type Rows = HashMap<String, String>;

pub(crate) fn read(host: &Host) -> Result<Rows, String> {
    let rows = host.local_data().config_list_values().map_err(|error| error.to_string())?;
    Ok(rows.into_iter().map(|row| (row.key, row.value)).collect())
}

pub(crate) fn get<'a>(rows: &'a Rows, name: &str) -> &'a str {
    rows.get(&resolve_config_key(name)).map_or("", String::as_str).trim()
}

pub(crate) fn write(host: &Host, name: &str, value: String) -> Result<(), String> {
    host.config_set_values(vec![ConfigWriteEntry { key: resolve_config_key(name), value }])
        .map_err(|error| error.to_string())
}

pub(crate) fn save(s: &mut State, name: &'static str, value: String) {
    s.backend.blocking(
        "config_set_values",
        move |host| write(host, name, value),
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// Remembers that `action` was just aimed at `user_id`, for the cooldown mark.
pub(crate) fn recent_action(s: &mut State, user_id: &str, action: &'static str) {
    let me = s.store.me().to_owned();
    if me.is_empty() || user_id.is_empty() {
        return;
    }
    let key = format!("{me}:{user_id}:{action}");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64);
    s.backend.blocking(
        "config_set_values",
        move |host| {
            let rows = read(host)?;
            let mut actions: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(get(&rows, "VRCX_recentActions")).unwrap_or_default();
            actions.insert(key, now.into());
            write(host, "VRCX_recentActions", serde_json::Value::Object(actions).to_string())
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}
