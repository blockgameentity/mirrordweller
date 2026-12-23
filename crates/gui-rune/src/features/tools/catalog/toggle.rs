//! The switches on the tools page: rules, apps, auto-reply and backups.

use vrcx_0_application_game::PresenceAutomationRuleKind;

use super::{status, status_load};
use crate::features::tools::common;
use crate::state::State;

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
        ("profile-backup", None) => backup(s, on),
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
