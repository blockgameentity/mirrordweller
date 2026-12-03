use super::*;

/// `hollowStatusDotClassName`: an outlined dot, for a user who is active but
/// whose status is not online.
pub(super) fn hollow_status_dot_class(status: Status) -> String {
    let (indicator, colour) = match status {
        Status::JoinMe => ("user-status-indicator joinme", "--status-joinme"),
        Status::AskMe => ("user-status-indicator askme", "--status-askme"),
        Status::Busy => ("user-status-indicator busy", "--status-busy"),
        _ => ("user-status-indicator online", "--status-online"),
    };
    format!("{indicator} border-[var({colour})] bg-background")
}

/// `userStatusDotClassName`: resolves the `$presence` on a friend, falling back
/// to the plain status.
#[must_use]
pub fn user_status_dot_class(friend: Option<&Value>) -> String {
    let Some(friend) = friend.filter(|f| f.is_object()) else {
        return String::new();
    };
    let status = friend.get("status").and_then(Value::as_str);
    match presence_of(friend) {
        Some(view) => view.dot_class(status.and_then(status_from_value)),
        None => status
            .and_then(status_from_value)
            .map(|status| status.solid_dot_class().to_owned())
            .unwrap_or_default(),
    }
}

/// `resolveUserPresenceStatus`: the status key a `$presence` produces.
#[must_use]
pub fn resolve_user_presence_status(friend: Option<&Value>) -> String {
    let Some(friend) = friend.filter(|f| f.is_object()) else {
        return String::new();
    };
    let status = friend.get("status").and_then(Value::as_str).unwrap_or("");
    match presence_of(friend) {
        Some(view) => view.status_key(status_from_value(status)),
        None => normalize_user_status(status),
    }
}

/// `userStatusIndicatorClassName`: the indicator classes, or empty when the
/// status should not draw one.
#[must_use]
pub fn status_indicator_class(friend: Option<&Value>, show_offline: bool, extra: &str) -> String {
    let status = resolve_user_presence_status(friend);
    let mut classes = vec!["x-user-status"];
    let suffix = match status.as_str() {
        "state-active" => "active",
        "active" => "online",
        "join me" => "joinme",
        "ask me" => "askme",
        "busy" => "busy",
        _ if show_offline && status == "offline" => "offline",
        _ => return String::new(),
    };
    classes.push(suffix);
    if !extra.is_empty() {
        classes.push(extra);
    }
    classes.join(" ")
}

/// `userStatusSortRank`.
#[must_use]
pub fn status_sort_rank(friend: Option<&Value>) -> u8 {
    match resolve_user_presence_status(friend).as_str() {
        "join me" => 0,
        "active" => 1,
        "ask me" => 2,
        "busy" => 3,
        "offline" => 5,
        // Anything else, including the empty string, sorts between busy and
        // offline exactly as the web fallback does.
        _ => 4,
    }
}

/// `statusLabelKeys` for the presence-derived keys, including the two that are
/// not [`Status`] variants (`state-active` and the location sentinels).
pub(super) fn label_lookup(key: &str) -> Option<(&'static str, &'static str)> {
    match key {
        "active" => Some(("dialog.user.status.online", "Online")),
        "state-active" => Some(("dialog.user.status.active", "Active")),
        "join me" => Some(("dialog.user.status.join_me", "Join Me")),
        "ask me" => Some(("dialog.user.status.ask_me", "Ask Me")),
        "busy" => Some(("dialog.user.status.busy", "Do Not Disturb")),
        "offline" => Some(("dialog.user.status.offline", "Offline")),
        "private" => Some(("location.private", "Private")),
        "traveling" => Some(("location.traveling", "Traveling")),
        _ => None,
    }
}

/// `userStatusLabel`: a translated label when a lookup answers, else the
/// English fallback. `state-active` is its own label — a user who is online but
/// whose client reports no world is "Active", not "Online".
#[must_use]
pub fn status_label(friend: Option<&Value>, lookup: impl Fn(&str) -> Option<String>) -> String {
    let status = label_status(friend);
    if status.is_empty() {
        return String::new();
    }
    let Some((key, fallback)) = label_lookup(&status) else {
        return status;
    };
    match lookup(key) {
        Some(label) if !label.is_empty() => label,
        _ => fallback.to_owned(),
    }
}

pub(super) fn label_status(friend: Option<&Value>) -> String {
    let resolved = resolve_user_presence_status(friend);
    let is_active_view = friend
        .and_then(presence_of)
        .is_some_and(|view| matches!(view, View::Active { .. }));
    if resolved != "offline" && is_active_view {
        "state-active".to_owned()
    } else {
        resolved
    }
}

/// `presenceOf`: the `$presence` field, when it is a well-formed view.
#[must_use]
pub fn presence_of(friend: &Value) -> Option<View> {
    let presence = friend.get("$presence")?;
    parse_presence(presence)
}

/// Reads a `PresenceView` from its JSON shape.
#[must_use]
pub fn parse_presence(value: &Value) -> Option<View> {
    let kind = value.get("kind")?.as_str()?;
    match kind {
        "offline" => Some(View::Offline),
        "active" => Some(View::Active {
            platform: value
                .get("platform")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        }),
        "online" | "pendingOffline" => {
            let place = parse_place(value.get("place")?)?;
            let platform = value
                .get("platform")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let online_since_ms = value.get("onlineSinceMs").and_then(Value::as_i64);
            if kind == "online" {
                return Some(View::Online {
                    place,
                    platform,
                    online_since_ms,
                });
            }
            let target = match value.get("target").and_then(Value::as_str) {
                Some("active") => Target::Active,
                _ => Target::Offline,
            };
            Some(View::PendingOffline {
                place,
                platform,
                online_since_ms,
                target,
                deadline_ms: value.get("deadlineMs").and_then(Value::as_i64).unwrap_or(0),
            })
        }
        _ => None,
    }
}

pub(super) fn parse_place(value: &Value) -> Option<Place> {
    let location = value.get("location")?;
    Some(Place {
        location: parse_location(location.get("tag").and_then(Value::as_str).unwrap_or("")),
        traveling_to: value
            .get("travelingTo")
            .filter(|t| t.is_object())
            .map(|t| parse_location(t.get("tag").and_then(Value::as_str).unwrap_or(""))),
    })
}

#[cfg(test)]
#[path = "presence_tests.rs"]
mod tests;
