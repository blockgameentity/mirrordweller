//! Opening a tool from the panel, as `triggerToolByKey` does: it counts as
//! recently used and goes wherever the tool lives.

use rune::Tx;
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};
use vrcx_0_host_desktop::shell_actions;

use crate::i18n;
use crate::shell;
use crate::state::{Route, State};
use crate::toolscatalog::{self, Action};

pub(super) fn route_for(key: &str) -> Option<Route> {
    Some(match key {
        "screenshot-metadata" => Route::ScreenshotMetadata,
        "gallery" => Route::Gallery,
        "inventory" => Route::Inventory,
        "vrchat-log" => Route::VrchatLog,
        "chatbox" => Route::Chatbox,
        "my-groups" => Route::MyGroups,
        "group-moderation" => Route::GroupModeration,
        _ => return None,
    })
}

pub fn open(s: &mut State, key: &str, tx: &mut Tx) {
    let Some(tool) = toolscatalog::tool(key) else { return };
    record(s, tool.key);
    match tool.action {
        Action::Route(_) => {
            if let Some(route) = route_for(tool.key) {
                shell::go(s, route, tx);
            }
        }
        Action::AppApi { method, success_message_key, error_message_key } => {
            folder(s, method, success_message_key, error_message_key);
        }
        Action::Dialog("group-calendar") => crate::features::groups::open_calendar(s, tx),
        Action::Dialog(_) | Action::StoreAction { .. } => {
            crate::features::tooldialogs::open(s, tool.key, tx);
        }
    }
}

fn record(s: &State, key: &'static str) {
    s.backend.blocking(
        "config_set_values",
        move |host| {
            let stored = resolve_config_key(toolscatalog::RECENT_TOOLS_CONFIG_KEY);
            let rows = host.local_data().config_list_values().map_err(|e| e.to_string())?;
            let row = rows.into_iter().find(|row| row.key == stored);
            let value = row.map_or_else(String::new, |row| row.value);
            let mut recent = toolscatalog::parse_quick_access(&value);
            recent.retain(|it| it != key);
            recent.insert(0, key.to_owned());
            recent.truncate(toolscatalog::RECENT_TOOLS_LIMIT);
            let value = serde_json::to_string(&recent).map_err(|e| e.to_string())?;
            host.config_set_values(vec![ConfigWriteEntry { key: stored, value }])
                .map_err(|e| e.to_string())
        },
        |_, result, _| {
            if let Err(error) = result {
                tracing::warn!(%error, "could not save the recent tools");
            }
        },
    );
    s.backend.send("app__telemetry_record_events", move |host| async move {
        let event = serde_json::from_value(serde_json::json!({ "type": "toolOpen", "tool": key }))
            .map_err(|error| error.to_string())?;
        host.record_telemetry_events(vec![event]);
        Ok::<_, String>(())
    });
}

fn folder(s: &State, method: &'static str, done: &'static str, failed: &'static str) {
    s.backend.blocking(
        "app__open_tool_folder",
        move |host| {
            match method {
                "OpenVrcPhotosFolder" => shell_actions::open_vrc_photos_folder(),
                "OpenVrcScreenshotsFolder" => shell_actions::open_vrc_screenshots_folder(),
                "OpenVrcxAppDataFolder" => shell_actions::open_existing_folder(host.app_data_path()),
                "OpenVrcAppDataFolder" => shell_actions::open_vrc_app_data_folder(),
                _ => shell_actions::open_crash_dumps_folder(),
            }
            .map_err(|error| error.to_string())
        },
        move |s, result, _tx| match result {
            Ok(true) => s.ui.toasts.success(i18n::display(done)),
            Ok(false) => s.ui.toasts.error(i18n::display(failed)),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
