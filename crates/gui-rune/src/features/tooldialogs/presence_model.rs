//! Presence automation rules. They are free-form JSON objects, edited in place
//! so that fields this version does not know survive a save.

use serde_json::{Value, json};

pub(super) const STATUSES: [(&str, &str); 4] = [
    ("join me", "dialog.user.status.join_me"),
    ("active", "dialog.user.status.online"),
    ("ask me", "dialog.user.status.ask_me"),
    ("busy", "dialog.user.status.busy"),
];

pub(super) const PRIORITIES: [(i64, &str); 3] = [
    (700, "view.tools.social_automation.priority_high"),
    (400, "view.tools.social_automation.priority_medium"),
    (100, "view.tools.social_automation.priority_low"),
];

pub(super) const DAYS: [&str; 7] = [
    "common.days.monday",
    "common.days.tuesday",
    "common.days.wednesday",
    "common.days.thursday",
    "common.days.friday",
    "common.days.saturday",
    "common.days.sunday",
];

pub(super) const PRESETS: [(&str, &str); 10] = [
    ("alone", "preset_alone"),
    ("withAnyone", "preset_with_anyone"),
    ("withAnyFriend", "preset_with_any_friend"),
    ("friendCountAtLeast", "preset_friend_count_at_least"),
    ("playerCountAtLeast", "preset_player_count_at_least"),
    ("withSelectedGroups", "preset_with_selected_groups"),
    ("withSelectedFriend", "preset_with_selected_friend"),
    ("inSelectedInstanceTypes", "preset_in_selected_room_types"),
    ("inFavoriteWorlds", "preset_in_favorite_worlds"),
    ("inSelectedGroupInstances", "preset_in_selected_group_instances"),
];

/// Wire values, in the order React lists them.
pub(super) const INSTANCE_TYPES: [&str; 9] = [
    "invite",
    "invite+",
    "friends",
    "friends+",
    "public",
    "groupPublic",
    "groupPlus",
    "groupOnly",
    "group",
];

pub(super) fn id_of(rule: &Value) -> &str {
    rule["id"].as_str().unwrap_or_default()
}

pub(super) fn enabled(rule: &Value) -> bool {
    rule["enabled"].as_bool() != Some(false)
}

pub(super) fn strings(rule: &Value, key: &str) -> Vec<String> {
    rule[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// Adds or removes `item` in the list `rule[key]`.
pub(super) fn toggle(rule: &mut Value, key: &str, item: &str) {
    let mut list = strings(rule, key);
    match list.iter().position(|have| have == item) {
        Some(index) => {
            list.remove(index);
        }
        None => list.push(item.to_owned()),
    }
    rule[key] = json!(list);
}

/// The priority option a stored number falls into.
pub(super) fn priority(rule: &Value, fallback: i64) -> i64 {
    match rule["priority"].as_i64().unwrap_or(fallback) {
        n if n >= 600 => 700,
        n if n >= 300 => 400,
        _ => 100,
    }
}

fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().collect()
}

fn new_id(prefix: &str, millis: u64, salt: u64) -> String {
    format!("{prefix}-{}-{:0>4}", base36(millis), base36(salt % 1_679_616))
}

pub(super) fn new_time_rule(label: &str, millis: u64, salt: u64) -> Value {
    json!({
        "id": new_id("time", millis, salt),
        "enabled": true,
        "domain": "time",
        "priority": 700,
        "label": label,
        "restorePreviousState": true,
        "conditions": [{ "type": "timeWindow", "start": "21:00", "end": "02:00", "days": [] }],
        "actions": {}
    })
}

pub(super) fn new_context_rule(label: &str, millis: u64, salt: u64) -> Value {
    let mut rule = json!({
        "id": new_id("context", millis, salt),
        "enabled": true,
        "domain": "context",
        "priority": 400,
        "label": label,
        "preset": "alone",
        "selectedGroups": [],
        "selectedInstanceGroupIds": [],
        "selectedInstanceTypes": ["public", "friends+"],
        "selectedWorldGroups": [],
        "specificFriendIds": [],
        "friendCountValue": 1,
        "playerCountValue": 1,
        "actions": { "status": "join me" }
    });
    rebuild(&mut rule);
    rule
}

fn window(rule: &Value) -> Option<&Value> {
    rule["conditions"].as_array()?.iter().find(|it| it["type"] == "timeWindow")
}

pub(super) fn time_of(rule: &Value, key: &str) -> String {
    let fallback = if key == "start" { "21:00" } else { "02:00" };
    window(rule).and_then(|it| it[key].as_str()).unwrap_or(fallback).to_owned()
}

pub(super) fn days(rule: &Value) -> Vec<i64> {
    window(rule)
        .and_then(|it| it["days"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect()
}

/// `HH:MM` on a 24 hour clock, padded, or `None`.
pub(super) fn clock(text: &str) -> Option<String> {
    let (hour, minute) = text.trim().split_once(':')?;
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    if !digits(hour) || !digits(minute) || hour.len() > 2 || minute.len() != 2 {
        return None;
    }
    let (hour, minute): (u8, u8) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then(|| format!("{hour:02}:{minute:02}"))
}

fn conditions(rule: &Value) -> Vec<Value> {
    rule["conditions"].as_array().cloned().unwrap_or_default()
}

/// Rewrites the time window, keeping it first.
pub(super) fn set_window(rule: &mut Value, change: impl FnOnce(&mut Value)) {
    let mut next = window(rule)
        .cloned()
        .unwrap_or_else(|| json!({ "type": "timeWindow", "start": "21:00", "end": "02:00", "days": [] }));
    change(&mut next);
    let mut all = vec![next];
    all.extend(conditions(rule).into_iter().filter(|it| it["type"] != "timeWindow"));
    rule["conditions"] = Value::Array(all);
}

pub(super) fn toggle_day(rule: &mut Value, day: i64) {
    let mut list = days(rule);
    match list.iter().position(|have| *have == day) {
        Some(index) => {
            list.remove(index);
        }
        None => list.push(day),
    }
    list.sort_unstable();
    set_window(rule, |window| window["days"] = json!(list));
}

pub(super) fn only_in_game(rule: &Value) -> bool {
    rule["conditions"]
        .as_array()
        .is_some_and(|all| all.iter().any(|it| it["type"] == "isGameRunning" && it["value"] != false))
}

pub(super) fn set_only_in_game(rule: &mut Value, on: bool) {
    let mut all: Vec<Value> =
        conditions(rule).into_iter().filter(|it| it["type"] != "isGameRunning").collect();
    if on {
        all.insert(0, json!({ "type": "isGameRunning" }));
    }
    rule["conditions"] = Value::Array(all);
}

/// Rebuilds a context rule's conditions from its preset and selections.
pub(super) fn rebuild(rule: &mut Value) {
    let preset = rule["preset"].as_str().unwrap_or("alone").to_owned();
    let mut types = strings(rule, "selectedInstanceTypes");
    if preset == "inSelectedGroupInstances" {
        types.retain(|kind| kind.starts_with("group"));
        rule["selectedInstanceTypes"] = json!(types);
    }
    let count = |key: &str| rule[key].as_i64().unwrap_or(1).max(1);
    let list = |key: &str| json!(strings(rule, key));
    let preset_condition = match preset.as_str() {
        "alone" => Some(json!({ "type": "isAlone" })),
        "withAnyone" => Some(json!({ "type": "withCompany" })),
        "withAnyFriend" => Some(json!({ "type": "hasAnyFriend" })),
        "friendCountAtLeast" => Some(json!({
            "type": "friendCount", "op": ">=", "value": count("friendCountValue")
        })),
        "playerCountAtLeast" => Some(json!({
            "type": "playerCount", "op": ">=", "value": count("playerCountValue")
        })),
        "withSelectedGroups" => {
            Some(json!({ "type": "hasFriendInGroups", "values": list("selectedGroups") }))
        }
        "withSelectedFriend" => {
            Some(json!({ "type": "hasSpecificFriend", "values": list("specificFriendIds") }))
        }
        "inFavoriteWorlds" => {
            Some(json!({ "type": "worldInFavoriteGroups", "values": list("selectedWorldGroups") }))
        }
        "inSelectedGroupInstances" => {
            Some(json!({ "type": "instanceGroupIn", "values": list("selectedInstanceGroupIds") }))
        }
        _ => None,
    };
    // A rule written by hand keeps the conditions it came with.
    if preset == "custom" {
        return;
    }
    let mut all = vec![json!({ "type": "isGameRunning" })];
    all.extend(preset_condition);
    if !types.is_empty() {
        all.push(json!({ "type": "instanceTypeIn", "values": types }));
    }
    rule["conditions"] = Value::Array(all);
}

/// The status the rule sets, if it sets one.
pub(super) fn status(rule: &Value) -> Option<&str> {
    let status = rule["actions"]["status"].as_str()?;
    STATUSES.iter().any(|(value, _)| *value == status).then_some(status)
}

pub(super) fn description(rule: &Value) -> Option<&str> {
    rule["actions"]["statusDescription"].as_str()
}

/// Sets or, with `None`, removes one of the rule's actions.
pub(super) fn set_action(rule: &mut Value, key: &str, value: Option<String>) {
    if !rule["actions"].is_object() {
        rule["actions"] = json!({});
    }
    let Some(actions) = rule["actions"].as_object_mut() else { return };
    match value {
        Some(value) => {
            actions.insert(key.to_owned(), Value::String(value));
        }
        None => {
            actions.remove(key);
        }
    }
}
