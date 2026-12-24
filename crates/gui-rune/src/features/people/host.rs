//! Talking to the runtime: typed inputs from JSON, the stored preferences and
//! the friends baseline.

use std::collections::HashMap;

use rune::Tx;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use vrcx_0_contracts::ConfigWriteEntry;

use crate::ui::table_layout::kit;
use super::list::layout::Friends;
use super::log::Columns as LogColumns;
use super::moderation::Columns as ModerationColumns;
use crate::state::State;
use crate::store::{Friend, Load};

/// A host input. The command layer's types have private fields, so they are
/// built the way the web build built them.
pub fn input<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

/// A host answer as the JSON the web build received.
pub fn value<T: Serialize>(answer: T) -> Result<Value, String> {
    serde_json::to_value(answer).map_err(|error| error.to_string())
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub const TYPE_FILTERS_LOG: &str = "config:vrcx_friendlogtablefilters";
pub const TYPE_FILTERS_MODERATION: &str = "config:vrcx_playermoderationtablefilters";

/// The settings these pages read.
#[derive(Debug, Clone, Default)]
pub struct Prefs {
    pub random_colours: bool,
    pub colour_style: String,
    pub hide_unfriends: bool,
    /// Sunday is 0.
    pub week_starts_on: Option<u32>,
    pub trust_colors: Option<Value>,
    /// The "max table size" setting.
    pub max_rows: usize,
}

impl Prefs {
    pub fn from_rows(rows: &HashMap<String, String>) -> Self {
        let get = |key: &str| rows.get(key).map(String::as_str);
        Self {
            random_colours: get("config:vrcx_randomusercolours") == Some("true"),
            colour_style: get("config:vrcx_randomusercolourstyle").unwrap_or("classic").to_owned(),
            hide_unfriends: get("config:vrcx_hideunfriends") == Some("true"),
            week_starts_on: get("weekStartsOn").and_then(|raw| raw.trim().parse::<u32>().ok()).map(|day| day % 7),
            trust_colors: get("config:vrcx_trustcolor").and_then(|raw| serde_json::from_str(raw).ok()),
            max_rows: get("config:vrcx_maxtablesize_v2").and_then(|raw| raw.parse().ok()).unwrap_or(500),
        }
    }
}

pub fn load_prefs(s: &mut State, _tx: &mut Tx) {
    s.backend.blocking(
        "config_list_values",
        |host| {
            host.local_data().config_list_values().map(|rows| {
                let mut rows: HashMap<String, String> =
                    rows.into_iter().map(|row| (row.key, row.value)).collect();
                rows.insert("weekStartsOn".to_owned(), host.config_string("weekStartsOn", "1"));
                for key in [Friends::STORAGE, LogColumns::STORAGE, ModerationColumns::STORAGE] {
                    if let Some(value) = host.storage_get(key) {
                        rows.insert(key.to_owned(), value);
                    }
                }
                rows
            })
        },
        |s, result, _tx| match result {
            Ok(rows) => apply_prefs(s, &rows),
            Err(error) => s.ui.toasts.error(format!("{}: {error}", crate::i18n::t("ui.tools.settings_read_failed", "Settings could not be read"))),
        },
    );
}

pub fn apply_prefs(s: &mut State, rows: &HashMap<String, String>) {
    let previous = s.features.people.prefs.clone();
    s.features.people.prefs = Prefs::from_rows(rows);
    kit::apply(Friends, s, rows.get(Friends::STORAGE).map(String::as_str));
    kit::apply(LogColumns, s, rows.get(LogColumns::STORAGE).map(String::as_str));
    kit::apply(ModerationColumns, s, rows.get(ModerationColumns::STORAGE).map(String::as_str));
    super::log::apply_filters(s, rows.get(TYPE_FILTERS_LOG).map(String::as_str), &previous);
    super::moderation::apply_filters(s, rows.get(TYPE_FILTERS_MODERATION).map(String::as_str));
}

pub fn save(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "config_set_values",
        move |host| {
            host.config_set_values(vec![ConfigWriteEntry { key: key.to_owned(), value }])
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(crate::i18n::t("ui.people.setting_save_failed", "The setting could not be saved: {error}").replace("{error}", &error.to_string()));
            }
        },
    );
}

/// Asks for the friends baseline again and puts it in the store.
pub fn reload_friends(s: &mut State) {
    let Some(session) = &s.store.session else { return };
    let user_id = session.user_id.clone();
    let request = json!({
        "userId": user_id,
        "endpoint": session.endpoint,
        "websocket": session.websocket,
        "currentUserSnapshot": session.user,
        "isFirstLoad": true,
    });
    s.store.roster.load = Load::Loading;
    s.backend.call(
        "social_friend_roster_baseline_get",
        move |host| async move {
            let output = host
                .social()
                .friend_roster_baseline(input(request)?)
                .await
                .map_err(|error| error.to_string())?;
            value(output)
        },
        move |s, result, _tx| {
            if s.store.me() != user_id {
                return;
            }
            match result {
                Ok(output) => apply_baseline(s, &output),
                Err(error) => s.store.roster.load = Load::Failed(error),
            }
        },
    );
}

pub fn apply_baseline(s: &mut State, output: &Value) {
    let stale = output.get("stale").and_then(Value::as_bool) == Some(true);
    let Some(snapshot) = output.get("snapshot").filter(|v| v.is_object() && !stale) else {
        s.store.roster.load = Load::Failed(text(output, "detail").to_owned());
        return;
    };
    let presence = snapshot.get("presenceById");
    s.store.roster.friends = snapshot
        .get("friendsById")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(id, record)| {
            let entry = presence.and_then(|presence| presence.get(id));
            (id.clone(), Friend::from_values(id, record, entry))
        })
        .collect();
    s.store.roster.load = Load::Ready;
    s.store.roster.touch();
    if output.get("friendLogChanged").and_then(Value::as_bool) == Some(true) {
        super::log::changed(s);
    }
    super::list::roster_changed(s);
}

/// A timestamp in this machine's time; anything else as it came.
pub fn when(value: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(value).map_or_else(
        |_| value.to_owned(),
        |at| at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string(),
    )
}
