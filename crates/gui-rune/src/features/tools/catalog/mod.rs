//! The tools page's state and what pressing a tool does.

mod groups;
pub mod status;
mod status_load;
mod toggle;
pub mod view;
mod demo;
pub use demo::demo;
mod row;

use std::collections::{BTreeSet, HashMap};

use rune::{PointerPress, TextEdit, Tx};
use rune_kit::shell::Reorder;
use vrcx_0_host_desktop::host_capabilities::{CapabilityStatus, current_host_capabilities};
use vrcx_0_host_desktop::shell_actions;

use super::common;
use crate::backend::events::Event;
use crate::i18n;
use crate::shell;
use crate::state::{Route, State};
use crate::toolscatalog::{self, Action, Tool};

/// What the tools page remembers.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub query: TextEdit,
    pub quick: Vec<String>,
    pub recent: Vec<String>,
    /// Tools this machine cannot run.
    pub unavailable: HashMap<&'static str, String>,
    pub status: status::Status,
    /// Tools whose list of rules or apps is folded away.
    pub collapsed: BTreeSet<&'static str>,
    /// Quick access is being arranged: its rows drag, the others add and remove.
    pub editing: bool,
    pub drag: Reorder,
    /// Where the right click that opened a row's menu happened.
    pub menu_at: Option<PointerPress>,
}

/// Re-reads the status lines after a tool dialog saved something.
pub fn refresh(s: &mut State) {
    status_load::load_local(s);
    status_load::load_recorder(s);
}

/// Reads the two lists, what the machine can do and each tool's status.
pub fn load(s: &mut State) {
    common::read_config(s, |s, rows, _tx| {
        let catalog = &mut s.features.tools.catalog;
        let quick = common::stored(&rows, toolscatalog::QUICK_ACCESS_CONFIG_KEY);
        catalog.quick = toolscatalog::parse_quick_access(quick.unwrap_or("[]"));
        let recent = common::stored(&rows, toolscatalog::RECENT_TOOLS_CONFIG_KEY);
        catalog.recent = toolscatalog::parse_quick_access(recent.unwrap_or("[]"));
        catalog.recent.truncate(toolscatalog::RECENT_TOOLS_LIMIT);
    });
    s.backend.blocking(
        "app__get_host_capabilities",
        |_| Ok::<_, String>(unavailable_tools()),
        |s, result, _tx| {
            if let Ok(unavailable) = result {
                s.features.tools.catalog.unavailable = unavailable;
            }
        },
    );
    status_load::load(s);
}

/// The tools this computer cannot run, each with the host's reason.
fn unavailable_tools() -> HashMap<&'static str, String> {
    let host = current_host_capabilities();
    let status = |name: &str| -> Option<&CapabilityStatus> {
        match name {
            "screenshotCache" => Some(&host.screenshot_cache),
            "vrchatPathDiscovery" => Some(&host.vrchat_path_discovery),
            "gameLaunch" => Some(&host.game_launch),
            "gameProcessMonitor" => Some(&host.game_process_monitor),
            "registryPrefs" => Some(&host.registry_prefs),
            _ => None,
        }
    };
    toolscatalog::TOOLS
        .iter()
        .filter_map(|tool| {
            let supported_only = tool.required_capability_mode == Some("supported");
            let missing = groups::capabilities(tool).find(|name| {
                !status(name).is_some_and(|it| {
                    if supported_only { it.supported && it.enabled } else { it.available }
                })
            })?;
            let reason = status(missing).and_then(|it| it.reason.clone());
            Some((tool.key, reason.unwrap_or_else(|| format!("{missing} is unavailable in the current host."))))
        })
        .collect()
}

pub fn on_event(s: &mut State, event: &Event) {
    status_load::on_event(s, event);
}

fn save_quick(s: &State) {
    let json = serde_json::to_string(&s.features.tools.catalog.quick).unwrap_or_default();
    common::write_config(s, toolscatalog::QUICK_ACCESS_CONFIG_KEY, json);
}

fn record(s: &mut State, key: &'static str) {
    let catalog = &mut s.features.tools.catalog;
    catalog.recent = groups::opened(&catalog.recent, key);
    let json = serde_json::to_string(&catalog.recent).unwrap_or_default();
    common::write_config(s, toolscatalog::RECENT_TOOLS_CONFIG_KEY, json);
    s.backend.send("app__telemetry_record_events", move |host| async move {
        let event = serde_json::from_value(serde_json::json!({ "type": "toolOpen", "tool": key }))
            .map_err(|error| error.to_string())?;
        host.record_telemetry_events(vec![event]);
        Ok::<_, String>(())
    });
}

/// Opens the tool `key`, wherever it lives.
pub fn trigger(s: &mut State, key: &str, tx: &mut Tx) {
    s.ui.open = None;
    let Some(tool) = toolscatalog::tool(key) else {
        let message = i18n::display_with(
            "service.tool_action_service.dynamic.unknown_tool_action_value",
            &[("value", key)],
        );
        s.ui.toasts.error(message);
        return;
    };
    if let Some(reason) = s.features.tools.catalog.unavailable.get(tool.key) {
        s.ui.toasts.error(reason.clone());
        return;
    }
    record(s, tool.key);
    match tool.action {
        Action::Route(_) => {
            if let Some(route) = route_for(tool.key) {
                shell::go(s, route, tx);
            }
        }
        Action::AppApi { method, success_message_key, error_message_key } => {
            open_folder(s, method, success_message_key, error_message_key);
        }
        Action::Dialog("group-calendar") => crate::features::groups::open_calendar(s, tx),
        Action::Dialog(_) | Action::StoreAction { .. } => open_dialog(s, tool, tx),
    }
}

fn route_for(key: &str) -> Option<Route> {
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

fn open_dialog(s: &mut State, tool: &Tool, tx: &mut Tx) {
    // tooldialogs knows which of the dialogs are its own and hands on the rest.
    crate::features::tooldialogs::open(s, tool.key, tx);
}

fn open_folder(s: &State, method: &'static str, done: &'static str, failed: &'static str) {
    s.backend.blocking(
        "app__open_tool_folder",
        move |host| {
            match method {
                "OpenVrcPhotosFolder" => shell_actions::open_vrc_photos_folder(),
                "OpenVrcScreenshotsFolder" => shell_actions::open_vrc_screenshots_folder(),
                "OpenVrcxAppDataFolder" => {
                    shell_actions::open_existing_folder(host.app_data_path())
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_listed_in_exactly_one_group() {
        let mut listed: Vec<&str> = groups::GROUPS.iter().flat_map(|g| g.tools).copied().collect();
        listed.sort_unstable();
        let mut all: Vec<&str> = toolscatalog::TOOLS.iter().map(|tool| tool.key).collect();
        all.sort_unstable();
        assert_eq!(listed, all);
    }

    #[test]
    fn quick_access_is_added_once_and_moves_past_hidden_tools() {
        let mut quick = Vec::new();
        assert!(groups::add(&mut quick, "gallery"));
        assert!(!groups::add(&mut quick, "gallery"));
        assert!(groups::add(&mut quick, "vrchat-log"));
        assert!(groups::add(&mut quick, "chatbox"));
        groups::shift(&mut quick, &["gallery", "chatbox"], "chatbox", true);
        assert_eq!(quick, ["chatbox", "vrchat-log", "gallery"]);
        groups::remove(&mut quick, "vrchat-log");
        assert_eq!(quick, ["chatbox", "gallery"]);
    }

    #[test]
    fn a_drag_moves_past_the_tools_this_machine_hides() {
        let mut quick: Vec<String> =
            ["gallery", "vrchat-log", "chatbox", "inventory"].map(String::from).to_vec();
        let shown = ["gallery", "chatbox", "inventory"];
        assert!(groups::reorder(&mut quick, &shown, 2, 0));
        assert_eq!(quick, ["inventory", "vrchat-log", "gallery", "chatbox"]);
        assert!(!groups::reorder(&mut quick, &shown, 0, 5));
    }

    #[test]
    fn the_recent_list_keeps_the_last_three_newest_first() {
        let mut recent = Vec::new();
        for key in ["gallery", "chatbox", "inventory", "vrchat-log", "chatbox"] {
            recent = groups::opened(&recent, key);
        }
        assert_eq!(recent, ["chatbox", "vrchat-log", "inventory"]);
    }

    #[test]
    fn opening_a_tool_records_it_and_goes_there() {
        let mut s = State::default();
        let mut runtime = rune::Runtime::new(
            s.clone(),
            |_: &State, _| rune::el().key("go"),
            (10.0, 10.0),
            rune::Env::new(true, 1.0),
        );
        runtime.update(|s, tx| trigger(s, "gallery", tx));
        runtime.update(|state, _| s = state.clone());
        assert_eq!(s.route, Route::Gallery);
        assert_eq!(s.features.tools.catalog.recent, ["gallery"]);
        assert!(s.backend.calls().contains(&"config_set_values"));
    }
}
