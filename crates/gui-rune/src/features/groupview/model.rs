//! What a group's answer means for the person looking at it.

use serde_json::Value;

pub fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// The first of `keys` that holds a non-empty string.
pub fn first<'a>(value: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().map(|key| str_of(value, key)).find(|text| !text.is_empty()).unwrap_or_default()
}

pub fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
    items.iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// A list answer, bare or under `key`.
pub fn list(value: Value, key: &str) -> Vec<Value> {
    let inner = match value {
        Value::Array(items) => return items,
        Value::Object(mut map) => map.remove(key),
        _ => None,
    };
    match inner {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    }
}

fn status(group: &Value) -> String {
    first(&group["myMember"], &["membershipStatus"])
        .to_owned()
        .max_or(str_of(group, "membershipStatus"))
        .to_lowercase()
}

trait OrElse {
    fn max_or(self, other: &str) -> String;
}

impl OrElse for String {
    fn max_or(self, other: &str) -> String {
        if self.is_empty() { other.to_owned() } else { self }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub status: String,
    pub member: bool,
    pub owner: bool,
    pub representing: bool,
    pub subscribed: bool,
    pub visibility: String,
}

impl Standing {
    pub fn of(group: &Value, me: &str) -> Self {
        let status = status(group);
        let mine = &group["myMember"];
        Self {
            member: status == "member",
            owner: !me.is_empty() && str_of(group, "ownerId") == me,
            representing: mine["isRepresenting"].as_bool().unwrap_or(false),
            subscribed: mine["isSubscribedToAnnouncements"].as_bool().unwrap_or(false),
            visibility: str_of(mine, "visibility").to_owned().max_or("visible"),
            status,
        }
    }

    pub fn can_leave(&self) -> bool {
        self.member && !self.owner
    }

    pub fn can_delete(&self, group: &Value) -> bool {
        self.member && self.owner && group["memberCount"].as_u64().unwrap_or(0) <= 1
    }

    /// The way in, when there is one: the label's key and English.
    pub fn join(&self, group: &Value) -> Option<(&'static str, &'static str)> {
        let state = str_of(group, "joinState").to_lowercase();
        if self.member || self.status == "requested" || self.status == "userblocked" {
            None
        } else if self.status == "invited" {
            Some(("ui.groupview.accept_invite", "Accept invite"))
        } else if state == "open" {
            Some(("ui.groupview.join", "Join group"))
        } else if state == "request" {
            Some(("ui.groupview.request_join", "Request to join"))
        } else {
            None
        }
    }
}

/// Whether the signed-in member holds `permission`, directly or through a role.
pub fn can(group: &Value, permission: &str) -> bool {
    let holds = |list: &Value| {
        strings(list).iter().any(|held| held == "*" || held == permission)
    };
    if holds(&group["myMember"]["permissions"]) {
        return true;
    }
    let mine = strings(&group["myMember"]["roleIds"]);
    roles(group)
        .iter()
        .any(|role| mine.iter().any(|id| id == str_of(role, "id")) && holds(&role["permissions"]))
}

pub fn can_any(group: &Value, permissions: &[&str]) -> bool {
    permissions.iter().any(|permission| can(group, permission))
}

pub fn roles(group: &Value) -> &[Value] {
    group["roles"].as_array().map(Vec::as_slice).unwrap_or_default()
}

pub fn role_name(name: &str) -> String {
    match name {
        "Group Owner" => crate::i18n::display("dialog.group.role_name.group_owner"),
        "Everyone" => crate::i18n::display("dialog.group.role_name.everyone"),
        "Member" => crate::i18n::display("dialog.group.role_name.member"),
        other => other.to_owned(),
    }
}

/// `dialog.group.values.<kind>.<value>`, or the raw value when unknown.
pub fn value_label(kind: &str, value: &str) -> String {
    let key = format!("dialog.group.values.{kind}.{value}");
    crate::i18n::t(&key, value)
}

pub fn date(text: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(text).map_or_else(
        |_| text.to_owned(),
        |at| at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string(),
    )
}

/// The picture of a file answer: its newest version, else a plain address.
pub fn file_url(file: &Value) -> &str {
    let versions = file["versions"].as_array().map(Vec::as_slice).unwrap_or_default();
    versions
        .iter()
        .rev()
        .map(|version| str_of(&version["file"], "url"))
        .find(|url| !url.is_empty())
        .unwrap_or_else(|| first(file, &["imageUrl", "thumbnailImageUrl", "iconUrl", "fileUrl", "url"]))
}
