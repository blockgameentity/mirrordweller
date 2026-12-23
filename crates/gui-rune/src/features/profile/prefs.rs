//! The config rows the profile reads and writes, under React's keys.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::host::{input, say};
use crate::state::State;

#[derive(Debug, Clone)]
pub(super) struct Prefs {
    pub hide_notes: bool,
    pub hide_memos: bool,
    pub background: bool,
    pub frame: bool,
    pub effect: bool,
    pub nameplate: bool,
    /// The mutual friends as a graph rather than a list.
    pub mutual_graph: bool,
    /// 0 is Sunday.
    pub week_start: usize,
    pub period: String,
    pub exclude_on: bool,
    pub exclude_start: i32,
    pub exclude_end: i32,
    pub avatar_sort: String,
    pub trust_colors: Value,
    /// `me:user:action` keys sent within the cooldown.
    pub recent: Vec<String>,
    /// Minutes an action is marked as just sent; 0 is off.
    pub cooldown: i64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            hide_notes: false,
            hide_memos: false,
            background: true,
            frame: true,
            effect: true,
            nameplate: true,
            mutual_graph: false,
            week_start: 1,
            period: "30".to_owned(),
            exclude_on: false,
            exclude_start: 1,
            exclude_end: 6,
            avatar_sort: "name".to_owned(),
            trust_colors: Value::Null,
            recent: Vec::new(),
            cooldown: 0,
        }
    }
}

/// `configRepository`'s database key.
pub(super) fn db_key(name: &str) -> String {
    let name = name.strip_prefix("VRCX_").unwrap_or(name);
    format!("config:vrcx_{}", name.to_lowercase())
}

impl Prefs {
    pub(super) fn from_rows(rows: &HashMap<String, String>) -> Self {
        let get = |name: &str| rows.get(&db_key(name)).map(String::as_str);
        let flag = |name: &str, default: bool| get(name).map_or(default, |v| v == "true");
        let number = |name: &str, default: i64| get(name).and_then(|v| v.parse().ok()).unwrap_or(default);
        let base = Self::default();
        let cooldown = if flag("recentActionCooldownEnabled", false) {
            number("recentActionCooldownMinutes", 60).clamp(1, 1440)
        } else {
            0
        };
        Self {
            hide_notes: flag("hideUserNotes", false),
            hide_memos: flag("hideUserMemos", false),
            background: flag("showUserDialogProfileBackground", true),
            frame: flag("showUserDialogAvatarFrame", true),
            effect: flag("showUserDialogProfileEffect", true),
            nameplate: flag("showUserDialogNameplateEffect", true),
            mutual_graph: get("UserDialogMutualView") == Some("graph"),
            week_start: usize::try_from(number("weekStartsOn", 1)).unwrap_or(1) % 7,
            period: get("activityFriendPeriodDays")
                .filter(|v| ["7", "30", "90", "180", "365", "all"].contains(v))
                .map_or(base.period, str::to_owned),
            exclude_on: flag("overlapExcludeEnabled", false),
            exclude_start: i32::try_from(number("overlapExcludeStart", 1)).unwrap_or(1),
            exclude_end: i32::try_from(number("overlapExcludeEnd", 6)).unwrap_or(6),
            avatar_sort: get("UserDialogAvatarSort")
                .filter(|v| ["name", "update", "createdAt"].contains(v))
                .map_or(base.avatar_sort, str::to_owned),
            trust_colors: get("trustColor")
                .and_then(|v| serde_json::from_str(v).ok())
                .unwrap_or(Value::Null),
            recent: recent_keys(get("recentActions"), cooldown, chrono::Utc::now().timestamp_millis()),
            cooldown,
        }
    }
}

/// Every config row, by database key.
pub(super) fn all(host: &crate::backend::Host) -> Result<HashMap<String, String>, String> {
    let rows = host.local_data().config_list_values().map_err(say)?;
    Ok(rows.into_iter().map(|row| (row.key, row.value)).collect())
}

/// Stores one preference under React's key.
pub(super) fn save(s: &mut State, name: &str, value: String) {
    let entry = json!({ "key": db_key(name), "value": value });
    s.backend.blocking(
        "config_set_values",
        move |host| {
            let entries = vec![input(entry)?];
            host.local_data().config_set_values(entries).map_err(say)
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// The actions of `recentActions` still inside the cooldown.
pub(super) fn recent_keys(stored: Option<&str>, minutes: i64, now_ms: i64) -> Vec<String> {
    let actions: serde_json::Map<String, Value> =
        stored.and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default();
    actions
        .into_iter()
        .filter(|(_, at)| {
            minutes > 0 && at.as_i64().is_some_and(|at| now_ms - at < minutes * 60_000)
        })
        .map(|(key, _)| key)
        .collect()
}

/// Remembers, under React's key, that `action` was just aimed at this person.
pub(super) fn record(s: &mut State, action: &str) {
    let me = s.store.me().to_owned();
    let id = s.features.profile.id.clone();
    if me.is_empty() || id.is_empty() {
        return;
    }
    let key = format!("{me}:{id}:{action}");
    if s.features.profile.prefs.cooldown > 0 {
        s.features.profile.prefs.recent.push(key.clone());
    }
    let now = chrono::Utc::now().timestamp_millis();
    s.backend.blocking(
        "config_set_values",
        move |host| {
            let stored = all(host)?.remove(&db_key("recentActions"));
            let mut actions: serde_json::Map<String, Value> =
                stored.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
            actions.insert(key, now.into());
            let value = Value::Object(actions).to_string();
            let entry = input(json!({ "key": db_key("recentActions"), "value": value }))?;
            host.local_data().config_set_values(vec![entry]).map_err(say)
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}
