//! One entry of the friendship history.

use std::cmp::Ordering;

use rune_kit::SortDir;
use serde::Deserialize;

use crate::vrchatids::is_user_id;

/// `FRIEND_LOG_TYPES`, grouped as the filter menu shows them.
pub const GROUPS: [(&str, [&str; 2]); 3] = [
    ("view.friend_log.groups.relationships", ["Friend", "Unfriend"]),
    ("view.friend_log.groups.requests", ["FriendRequest", "CancelFriendRequest"]),
    ("view.friend_log.groups.profile_changes", ["DisplayName", "TrustLevel"]),
];

pub const UNKNOWN: &str = "Unknown";

pub fn is_type(value: &str) -> bool {
    GROUPS.iter().any(|(_, types)| types.contains(&value))
}

/// The stored type filter: a JSON list of known types.
pub fn parse_types(raw: Option<&str>) -> Vec<String> {
    raw.and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(raw).ok())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().filter(|t| is_type(t)).map(str::to_owned))
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub row_id: i64,
    pub created_at: String,
    pub r#type: String,
    pub user_id: String,
    pub display_name: String,
    pub previous_display_name: String,
    pub trust_level: String,
    pub previous_trust_level: String,
    pub friend_number: i64,
}

impl Entry {
    pub fn key(&self) -> String {
        if self.row_id > 0 {
            format!("row:{}", self.row_id)
        } else {
            format!("{}:{}:{}", self.created_at, self.r#type, self.user_id)
        }
    }
}

/// A stored name, unless it is one of the placeholders older builds wrote.
pub fn real_name<'a>(value: &'a str, user_id: &str) -> Option<&'a str> {
    let value = value.trim();
    let placeholder = value.is_empty()
        || value == user_id.trim()
        || value == UNKNOWN
        || is_user_id(Some(value));
    (!placeholder).then_some(value)
}

/// Oldest first.
fn by_date(a: &Entry, b: &Entry) -> Ordering {
    let parse = |e: &Entry| crate::iso::parse_millis(&e.created_at);
    match (parse(a), parse(b)) {
        (Some(x), Some(y)) if x != y => x.cmp(&y),
        _ => a.row_id.cmp(&b.row_id),
    }
}

pub fn compare(a: &Entry, b: &Entry, column: &str, dir: SortDir) -> Ordering {
    match column {
        "type" => dir.apply(a.r#type.cmp(&b.r#type)).then_with(|| by_date(b, a)),
        _ => dir.apply(by_date(a, b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_names_are_not_shown_as_names() {
        let id = "usr_11111111-2222-3333-4444-555555555555";
        assert_eq!(real_name("Kit", id), Some("Kit"));
        for bad in ["", "  ", id, "Unknown", "usr_99999999-2222-3333-4444-555555555555"] {
            assert_eq!(real_name(bad, id), None, "{bad:?}");
        }
    }

    #[test]
    fn the_stored_type_filter_drops_what_it_does_not_know() {
        assert_eq!(parse_types(Some(r#"["Friend","Nope",3,"TrustLevel"]"#)), ["Friend", "TrustLevel"]);
        assert!(parse_types(Some("oops")).is_empty());
    }
}
