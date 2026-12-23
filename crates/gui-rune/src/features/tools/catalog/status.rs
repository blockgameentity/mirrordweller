//! The line each tool shows about itself: rules that are on, apps, backups,
//! connections, the offline recorder and unopened inventory bundles.

use serde_json::Value;
use crate::i18n;


#[derive(Debug, Clone, Default)]
pub struct Status {
    pub time_rules: Vec<Item>,
    pub context_rules: Vec<Item>,
    /// Whether invite requests are answered automatically, once read.
    pub auto_invite: Option<bool>,
    pub launcher: Option<Launcher>,
    pub backup: Option<Backup>,
    pub connections: usize,
    /// The offline recorder's last probe, as the runtime sends it.
    pub recorder: Value,
    pub bundles: usize,
}

/// One rule or app under its tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub on: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Launcher {
    pub on: bool,
    pub apps: Vec<Item>,
}

#[derive(Debug, Clone, Default)]
pub struct Backup {
    pub on: bool,
    pub has_target: bool,
    pub last: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Active,
    Neutral,
    Warning,
}

/// What a row shows beside its tool.
#[derive(Debug, Clone)]
pub struct Line<'a> {
    pub text: String,
    pub tone: Tone,
    /// The switch and where it stands.
    pub on: Option<bool>,
    pub items: &'a [Item],
}

impl Status {
    pub fn line(&self, key: &str, me: &str) -> Option<Line<'_>> {
        let plain = |text: String, tone| Line { text, tone, on: None, items: &[] };
        match key {
            "presence-schedule" => rules_line(&self.time_rules),
            "presence-room-rules" => rules_line(&self.context_rules),
            "presence-invite-requests" => {
                let on = self.auto_invite?;
                let tone = if on { Tone::Active } else { Tone::Neutral };
                Some(Line { text: String::new(), tone, on: Some(on), items: &[] })
            }
            "app-launcher" => {
                let launcher = self.launcher.as_ref().filter(|it| !it.apps.is_empty())?;
                Some(Line {
                    text: counted("view.tools.status.apps_count", launcher.apps.len()),
                    tone: if launcher.on { Tone::Active } else { Tone::Neutral },
                    on: Some(launcher.on),
                    items: &launcher.apps,
                })
            }
            "profile-backup" => {
                let backup = self.backup.as_ref().filter(|it| it.has_target)?;
                let text = match backup.last.as_deref() {
                    Some(at) => i18n::display_with(
                        "view.tools.status.last_backup",
                        &[("date", &date_time(at))],
                    ),
                    None => i18n::display("view.tools.status.automatic_backup"),
                };
                let tone = if backup.on { Tone::Active } else { Tone::Neutral };
                Some(Line { text, tone, on: Some(backup.on), items: &[] })
            }
            "llm-endpoints" if self.connections > 0 => Some(plain(
                counted("view.tools.status.connections_configured", self.connections),
                Tone::Neutral,
            )),
            "offline-record" => recorder_line(&self.recorder, me).map(|(text, tone)| plain(text, tone)),
            "inventory" if self.bundles > 0 => Some(plain(
                counted("view.tools.status.unopened_bundles", self.bundles),
                Tone::Active,
            )),
            _ => None,
        }
    }
}

fn counted(key: &str, count: usize) -> String {
    i18n::display_with(key, &[("count", &count.to_string())])
}

fn date_time(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso).map_or_else(
        |_| iso.to_owned(),
        |at| at.with_timezone(&chrono::Local).format("%-d %b %Y, %H:%M").to_string(),
    )
}

fn rules_line(rules: &[Item]) -> Option<Line<'_>> {
    let total = rules.len();
    let enabled = rules.iter().filter(|rule| rule.on).count();
    if total == 0 {
        return None;
    }
    let (text, tone) = if enabled == 0 {
        (counted("view.tools.status.rules_configured_off", total), Tone::Neutral)
    } else if enabled == total {
        (counted("view.tools.status.rules_enabled", enabled), Tone::Active)
    } else {
        let text = i18n::display_with(
            "view.tools.status.rules_enabled_of_total",
            &[("enabled", &enabled.to_string()), ("total", &total.to_string())],
        );
        (text, Tone::Active)
    };
    Some(Line { text, tone, on: None, items: rules })
}

/// `resolveOfflineRecordHealth`, as words.
pub fn recorder_line(probe: &Value, me: &str) -> Option<(String, Tone)> {
    let state = probe["state"].as_str()?;
    let health = |name: &str| i18n::display(&format!("offline_record.health.{name}"));
    let failure = |name: &str| Some((health(name), Tone::Warning));
    match state {
        "notConfigured" => return None,
        "unreachable" => return failure("unreachable"),
        "unauthorized" => return failure("unauthorized"),
        "clientTooOld" => return failure("client_too_old"),
        "loggerTooOld" => return failure("logger_too_old"),
        "badResponse" => return failure("bad_response"),
        "betaRecorder" => return failure("beta_recorder"),
        "connected" => {}
        _ => return None,
    }
    let status = &probe["status"];
    let session = status["session"]["state"].as_str()?;
    let account = status["accountId"].as_str().unwrap_or_default();
    if session != "noCredentials" && !account.is_empty() && !me.is_empty() && account != me {
        return failure("account_mismatch");
    }
    match session {
        "recording" => {
            let unsynced = status["unsyncedFrames"].as_u64().unwrap_or(0);
            let text = if unsynced > 0 {
                i18n::display_with(
                    "offline_record.status_unsynced",
                    &[("count", &unsynced.to_string())],
                )
            } else {
                health("recording")
            };
            Some((text, Tone::Active))
        }
        "loggingIn" => failure("logging_in"),
        "reconnecting" => failure("reconnecting"),
        "awaitingTwoFactor" => failure("two_factor"),
        "noCredentials" => failure("no_credentials"),
        "loginFailed" => failure("login_failed"),
        _ => None,
    }
}

fn day_name(day: i64) -> Option<&'static str> {
    let names = [
        "common.days.monday",
        "common.days.tuesday",
        "common.days.wednesday",
        "common.days.thursday",
        "common.days.friday",
        "common.days.saturday",
        "common.days.sunday",
    ];
    names.get(usize::try_from(day - 1).ok()?).copied()
}

fn preset_key(preset: &str) -> &'static str {
    match preset {
        "alone" => "view.tools.social_automation.preset_alone",
        "withAnyone" => "view.tools.social_automation.preset_with_anyone",
        "withAnyFriend" => "view.tools.social_automation.preset_with_any_friend",
        "friendCountAtLeast" => "view.tools.social_automation.preset_friend_count_at_least",
        "playerCountAtLeast" => "view.tools.social_automation.preset_player_count_at_least",
        "withSelectedGroups" => "view.tools.social_automation.preset_with_selected_groups",
        "withSelectedFriend" => "view.tools.social_automation.preset_with_selected_friend",
        "inSelectedInstanceTypes" => "view.tools.social_automation.preset_in_selected_room_types",
        "inFavoriteWorlds" => "view.tools.social_automation.preset_in_favorite_worlds",
        "inSelectedGroupInstances" => {
            "view.tools.social_automation.preset_in_selected_group_instances"
        }
        _ => "view.tools.social_automation.preset_custom",
    }
}

fn rule(value: &Value, fallback: &str, detail: String) -> Item {
    let label = value["label"].as_str().filter(|label| !label.is_empty());
    Item {
        id: value["id"].as_str().unwrap_or_default().to_owned(),
        label: label.map_or_else(|| i18n::display(fallback), str::to_owned),
        detail,
        on: value["enabled"] != false,
    }
}

pub fn time_rule(value: &Value) -> Item {
    let window = value["conditions"]
        .as_array()
        .and_then(|list| list.iter().find(|it| it["type"] == "timeWindow"));
    let text = |name: &str, fallback: &str| {
        window.and_then(|it| it[name].as_str()).unwrap_or(fallback).to_owned()
    };
    let mut days: Vec<i64> = window
        .and_then(|it| it["days"].as_array())
        .map(|list| list.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default();
    days.sort_unstable();
    let days = if days.is_empty() {
        i18n::display("view.tools.social_automation.every_day")
    } else {
        let names: Vec<String> =
            days.into_iter().filter_map(day_name).map(i18n::display).collect();
        names.join(", ")
    };
    let detail = format!("{} - {} / {days}", text("start", "21:00"), text("end", "02:00"));
    rule(value, "view.tools.social_automation.schedule_rule_default", detail)
}

pub fn context_rule(value: &Value) -> Item {
    let preset = value["preset"].as_str().unwrap_or("alone");
    let detail = i18n::display(preset_key(preset));
    rule(value, "view.tools.social_automation.room_rule_default", detail)
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
