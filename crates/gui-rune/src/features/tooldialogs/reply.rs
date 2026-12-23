//! Invite request auto reply: who is invited back without asking.

use serde_json::Value;
use vrcx_0_contracts::ConfigWriteEntry;
use vrcx_0_contracts::vrchat_requests::InviteMessageType;

use super::frame::words;
use crate::state::State;
use crate::store::Load;

pub(super) const OFF: &str = "Off";
pub(super) const ALL: &str = "All Favorites";
pub(super) const SELECTED: &str = "Selected Favorites";

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Settings {
    pub mode: String,
    pub groups: Vec<String>,
    pub statuses: Vec<String>,
    /// Empty for no message.
    pub slot: String,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Reply {
    pub load: Load,
    pub values: Settings,
    /// (slot, message) of the saved invite messages.
    pub messages: Vec<(i64, String)>,
    pub generation: u64,
}

/// Older versions stored a boolean.
pub(super) fn mode(stored: &str) -> &'static str {
    match stored {
        "true" | ALL => ALL,
        SELECTED => SELECTED,
        _ => OFF,
    }
}

pub(super) fn list(stored: &str) -> Vec<String> {
    serde_json::from_str::<Vec<Value>>(stored)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

pub(super) fn messages(body: &Value) -> Vec<(i64, String)> {
    let rows: Vec<&Value> = match body {
        Value::Array(rows) => rows.iter().collect(),
        Value::Object(map) => match map.get("messages").and_then(Value::as_array) {
            Some(rows) => rows.iter().collect(),
            None => map.values().collect(),
        },
        _ => Vec::new(),
    };
    let mut out: Vec<(i64, String)> = rows
        .into_iter()
        .filter(|row| row.is_object())
        .enumerate()
        .filter_map(|(index, row)| {
            let slot = match &row["slot"] {
                Value::Null => index as i64,
                slot => slot.as_i64().or_else(|| slot.as_str()?.parse().ok())?,
            };
            let message = row["message"].as_str().or_else(|| row["text"].as_str());
            Some((slot, message.unwrap_or_default().to_owned()))
        })
        .collect();
    out.sort_by_key(|(slot, _)| *slot);
    out
}

/// The row of the config table a setting lives in.
fn row(name: &str) -> String {
    format!("config:vrcx_{}", name.to_lowercase())
}

pub(super) fn load(s: &mut State) {
    let generation = s.features.tooldialogs.reply.generation + 1;
    s.features.tooldialogs.reply =
        Reply { load: Load::Loading, generation, ..Reply::default() };
    s.backend.blocking(
        "app__config_get_values",
        |host| {
            Ok::<_, String>(Settings {
                mode: mode(&host.config_string("autoAcceptInviteRequests", OFF)).to_owned(),
                groups: list(&host.config_string("autoAcceptInviteGroups", "[]")),
                statuses: list(&host.config_string("autoAcceptInviteStatuses", "[]")),
                slot: host.config_string("autoAcceptInviteMessageSlot", ""),
            })
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.reply;
            if data.generation != generation {
                return;
            }
            match result {
                Ok(values) => {
                    data.values = values;
                    data.load = Load::Ready;
                }
                Err(error) => data.load = Load::Failed(error),
            }
        },
    );
    load_messages(s);
}

pub(super) fn load_messages(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let generation = s.features.tooldialogs.reply.generation;
    s.backend.call(
        "app__vrchat_tools_invite_messages_get",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .invite_messages(me, InviteMessageType::Message)
                .await
                .map_err(|error| error.to_string())?;
            if !(200..300).contains(&response.status) {
                return Err(format!("VRChat answered with status {}", response.status));
            }
            serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let data = &mut s.features.tooldialogs.reply;
            // Without them a slot is still shown by number.
            if data.generation != generation {
                return;
            }
            if let Ok(body) = result {
                data.messages = messages(&body);
            }
        },
    );
}

/// Applies a change and writes the setting it touched.
pub(super) fn change(s: &mut State, apply: impl FnOnce(&mut Settings)) {
    let before = s.features.tooldialogs.reply.values.clone();
    apply(&mut s.features.tooldialogs.reply.values);
    let after = &s.features.tooldialogs.reply.values;
    let mut entries = Vec::new();
    let mut put = |name: &str, value: String| {
        entries.push(ConfigWriteEntry { key: row(name), value });
    };
    if after.mode != before.mode {
        put("autoAcceptInviteRequests", after.mode.clone());
    }
    if after.groups != before.groups {
        put("autoAcceptInviteGroups", serde_json::json!(after.groups).to_string());
    }
    if after.statuses != before.statuses {
        put("autoAcceptInviteStatuses", serde_json::json!(after.statuses).to_string());
    }
    if after.slot != before.slot {
        put("autoAcceptInviteMessageSlot", after.slot.clone());
    }
    if entries.is_empty() {
        return;
    }
    let generation = s.features.tooldialogs.reply.generation;
    s.backend.blocking(
        "app__config_set_values",
        move |host| host.config_set_values(entries).map_err(|error| error.to_string()),
        move |s, result, _tx| {
            crate::features::tools::refresh_status(s);
            if let Err(error) = result {
                let title = words("view.tools.social_automation.failed_to_save_invite_settings");
                s.ui.toasts.error(format!("{title}: {error}"));
                if s.features.tooldialogs.reply.generation == generation {
                    s.features.tooldialogs.reply.values = before;
                }
            }
        },
    );
}
