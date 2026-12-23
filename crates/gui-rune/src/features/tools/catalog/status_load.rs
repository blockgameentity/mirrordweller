//! Reading what each tool's line is made of.

use serde_json::Value;

/// The bundle React never counts.
const IGNORED_BUNDLE: &str = "invt_08e50f24-8807-4ec2-a0f9-9e008371280b";
use vrcx_0_application_game::PresenceAutomationRuleKind;
use vrcx_0_contracts::resolve_config_key;
use vrcx_0_host_desktop::auto_launch::{AppLauncherScope, AppLauncherSnapshot};

use super::status::{Backup, Item, Launcher, Status, context_rule, time_rule};
use crate::backend::events::Event;
use crate::i18n;
use crate::state::State;

const INVITE_MODE_KEY: &str = "autoAcceptInviteRequests";

pub(super) fn items<E: serde::Serialize>(rules: &[E], read: fn(&Value) -> Item) -> Vec<Item> {
    rules
        .iter()
        .filter_map(|rule| serde_json::to_value(rule).ok())
        .filter(Value::is_object)
        .map(|rule| read(&rule))
        .collect()
}

pub(super) fn launcher(snapshot: &AppLauncherSnapshot) -> Launcher {
    Launcher {
        on: snapshot.enabled,
        apps: snapshot
            .entries
            .iter()
            .map(|entry| Item {
                id: entry.id.clone(),
                label: entry.name.clone(),
                detail: i18n::display(match entry.scope {
                    AppLauncherScope::All => "dialog.app_launcher.scope_all",
                    AppLauncherScope::Vr => "dialog.app_launcher.scope_vr",
                    AppLauncherScope::Desktop => "dialog.app_launcher.scope_desktop",
                }),
                on: entry.enabled,
            })
            .collect(),
    }
}

fn status(s: &mut State) -> &mut Status {
    &mut s.features.tools.catalog.status
}

/// What the database and the running host already know.
struct Local {
    time: Vec<Item>,
    context: Vec<Item>,
    auto_invite: Option<bool>,
    launcher: Option<Launcher>,
    backup: Backup,
}

/// What is read without asking another machine.
pub fn load_local(s: &mut State) {
    s.backend.blocking(
        "app__presence_automation_rules_get",
        |host| {
            let rules = |kind| host.presence_automation_rules(kind).map_err(|e| e.to_string());
            let key = resolve_config_key(INVITE_MODE_KEY);
            let auto_invite = host.local_data().config_list_values().ok().map(|rows| {
                rows.iter().any(|row| row.key == key && row.value != "Off")
            });
            let supported = {
                let host = vrcx_0_host_desktop::host_capabilities::current_host_capabilities();
                host.game_process_monitor.supported && host.game_launch.supported
            };
            let settings = host.profile_backup().settings();
            Ok::<_, String>(Local {
                time: items(&rules(PresenceAutomationRuleKind::Time)?, time_rule),
                context: items(&rules(PresenceAutomationRuleKind::Context)?, context_rule),
                auto_invite,
                launcher: supported.then(|| launcher(&host.app_launcher_snapshot())),
                backup: Backup {
                    on: settings.auto_enabled,
                    has_target: !settings.auto_target_dir.is_empty(),
                    last: settings.last_auto_at,
                },
            })
        },
        |s, result, _tx| match result {
            Ok(local) => {
                let status = status(s);
                status.time_rules = local.time;
                status.context_rules = local.context;
                status.auto_invite = local.auto_invite;
                status.launcher = local.launcher;
                status.backup = Some(local.backup);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
    s.backend.call(
        "app__llm_endpoint_list",
        |host| async move {
            let list = host.assistant().await?.endpoint_list().map_err(|e| e.to_string())?;
            Ok::<_, String>(list.len())
        },
        // A tool that cannot be asked simply shows no line, as React's does.
        |s, result, _tx| status(s).connections = result.unwrap_or(0),
    );
}

pub fn load(s: &mut State) {
    load_local(s);
    load_recorder(s);
    load_bundles(s);
}

/// The recorder is another machine, asked on its own.
pub fn load_recorder(s: &mut State) {
    s.backend.call(
        "app__feed_logger_status",
        |host| async move {
            let probe = host.feed_logger().probe().await.map_err(|e| e.to_string())?;
            serde_json::to_value(probe).map_err(|e| e.to_string())
        },
        |s, result, _tx| {
            if let Ok(probe) = result {
                status(s).recorder = probe;
            }
        },
    );
}

fn load_bundles(s: &State) {
    if !s.signed_in {
        return;
    }
    s.backend.call(
        "app__vrchat_media_inventory_items_get",
        |host| async move {
            let params = serde_json::from_value(serde_json::json!({
                "n": 100, "offset": 0, "types": "bundle", "order": "newest",
            }))
            .map_err(|e| e.to_string())?;
            let response =
                host.vrchat_remote().inventory_items(params).await.map_err(|e| e.to_string())?;
            serde_json::to_value(response).map_err(|e| e.to_string())
        },
        |s, result, _tx| {
            if let Ok(response) = result {
                status(s).bundles = count_bundles(&response["json"]);
            }
        },
    );
}

pub fn count_bundles(body: &Value) -> usize {
    body["data"].as_array().map_or(0, |list| {
        list.iter()
            .filter(|item| {
                item["id"].as_str().is_some_and(|id| !id.is_empty())
                    && item["templateId"] != IGNORED_BUNDLE
            })
            .count()
    })
}

pub fn on_event(s: &mut State, event: &Event) {
    match event.name.as_str() {
        "feedLoggerHealth" => status(s).recorder = event.payload.clone(),
        "appLauncherSnapshot" => {
            let snapshot = &event.payload["snapshot"];
            if let (Some(on), Some(launcher)) =
                (snapshot["enabled"].as_bool(), status(s).launcher.as_mut())
            {
                launcher.on = on;
            }
        }
        // A finished backup moves "last backup".
        "profileBackupStatus" if event.payload["lastOutcome"]["succeeded"] == true
            && crate::features::route_on_screen(s, crate::Route::Tools) => {
                load(s);
            }
        _ => {}
    }
}

