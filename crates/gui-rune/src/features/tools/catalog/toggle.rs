//! The switches on the tools page: rules, apps, auto-reply and backups.

use vrcx_0_application_game::PresenceAutomationRuleKind;

use super::{status, status_load};
use crate::features::tools::common;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// Flips what the switch of `tool` (or of its `item`) stands for.
pub(super) fn set(s: &mut State, tool: &'static str, item: Option<String>, on: bool) {
    match (tool, item) {
        ("presence-schedule", Some(id)) => rule(s, PresenceAutomationRuleKind::Time, id, on),
        ("presence-room-rules", Some(id)) => rule(s, PresenceAutomationRuleKind::Context, id, on),
        ("presence-invite-requests", None) => {
            common::write_config(
                s,
                "autoAcceptInviteRequests",
                if on { "All Favorites" } else { "Off" },
            );
            s.features.tools.catalog.status.auto_invite = Some(on);
        }
        ("app-launcher", item) => launcher(s, item, on),
        ("profile-backup", None) if on => backup(s, true),
        ("profile-backup", None) => leave_recorder(s),
        _ => {}
    }
}

fn rule(s: &State, kind: PresenceAutomationRuleKind, id: String, on: bool) {
    s.backend.blocking(
        "app__presence_automation_rule_enabled_set",
        move |host| {
            let rules = host
                .set_presence_automation_rule_enabled(kind, &id, on)
                .map_err(|e| e.to_string())?;
            let read = match kind {
                PresenceAutomationRuleKind::Time => status::time_rule,
                PresenceAutomationRuleKind::Context => status::context_rule,
            };
            Ok::<_, String>(status_load::items(&rules, read))
        },
        move |s, result, _tx| match result {
            Ok(items) => {
                let status = &mut s.features.tools.catalog.status;
                match kind {
                    PresenceAutomationRuleKind::Time => status.time_rules = items,
                    PresenceAutomationRuleKind::Context => status.context_rules = items,
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn launcher(s: &State, entry: Option<String>, on: bool) {
    s.backend.blocking(
        "app__app_launcher_enabled_set",
        move |host| {
            let snapshot = match entry {
                Some(id) => host.set_app_launcher_entry_enabled(&id, on),
                None => host.set_app_launcher_enabled(on),
            };
            snapshot.map(|it| status_load::launcher(&it)).map_err(|e| e.to_string())
        },
        |s, result, _tx| match result {
            Ok(launcher) => s.features.tools.catalog.status.launcher = Some(launcher),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn backup(s: &State, on: bool) {
    s.backend.blocking(
        "app__profile_backup_set_settings",
        move |host| {
            let mut settings = host.profile_backup().settings();
            settings.auto_enabled = on;
            host.profile_backup()
                .set_settings(settings)
                .map(|it| it.auto_enabled)
                .map_err(|e| e.to_string())
        },
        |s, result, _tx| match result {
            Ok(on) => {
                if let Some(backup) = s.features.tools.catalog.status.backup.as_mut() {
                    backup.on = on;
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn failed(s: &mut State) {
    s.ui.toasts.error(i18n::display("offline_record.action_failed"));
}

/// The offline recorder needs automatic backups, so turning them off removes
/// it, after asking.
fn leave_recorder(s: &mut State) {
    s.backend.blocking(
        "app__feed_logger_settings_get",
        |host| host.feed_logger().settings_view().map_err(|e| e.to_string()),
        |s, result, _tx| match result {
            Ok(settings) if settings.address.as_deref().unwrap_or_default().is_empty() => {
                backup(s, false);
            }
            Ok(_) => {
                s.ui.confirm = Some(
                    Confirm::new(
                        i18n::display("offline_record.backup_off_confirm_title"),
                        i18n::display("offline_record.backup_off_confirm_description"),
                        i18n::display("offline_record.backup_off_confirm"),
                        |s, _| sync_recorder(s),
                    )
                    .danger(),
                );
            }
            Err(_) => failed(s),
        },
    );
}

/// Asks whether to go on although the step `what` failed.
fn anyway(s: &mut State, what: &str, next: fn(&mut State)) {
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display(&format!("offline_record.{what}_failed_title")),
            i18n::display(&format!("offline_record.{what}_failed_description")),
            i18n::display("offline_record.continue_anyway"),
            move |s, _| next(s),
        )
        .danger(),
    );
}

fn sync_recorder(s: &mut State) {
    let probe = &s.features.tools.catalog.status.recorder;
    if probe["state"] == "connected" && probe["status"]["unsyncedFrames"].as_u64() == Some(0) {
        unpair(s);
        return;
    }
    s.backend.call(
        "app__feed_logger_sync",
        |host| async move { host.feed_logger().sync_now().await.map(|_| ()) },
        |s, result, _tx| match result {
            Ok(()) => unpair(s),
            Err(_) => anyway(s, "sync", unpair),
        },
    );
}

fn unpair(s: &mut State) {
    s.backend.call(
        "app__feed_logger_unpair",
        |host| async move { host.feed_logger().unpair().await },
        |s, result, _tx| match result {
            Ok(()) => forget(s),
            Err(_) => anyway(s, "sign_out", forget),
        },
    );
}

fn forget(s: &mut State) {
    s.backend.blocking(
        "app__feed_logger_settings_clear",
        |host| host.feed_logger().clear_settings().map_err(|e| e.to_string()),
        |s, result, _tx| match result {
            Ok(()) => {
                s.features.tools.catalog.status.recorder = serde_json::Value::Null;
                backup(s, false);
            }
            Err(_) => failed(s),
        },
    );
}
