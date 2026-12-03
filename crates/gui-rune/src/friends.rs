//! Friend location rows, ported 1:1 from
//! `src/features/friends/friends-locations-rows/{normalization,names,targets}.ts`,
//! `src/features/friends/friendListDisplay.ts` and
//! `src/features/search/searchResults.ts`.

use serde_json::{Map, Value};

use crate::location::{ParsedLocation, parse_location};

/// `VRCHAT_ID_PREFIX`.
pub static VRCHAT_ID_PREFIX: [(&str, &str); 6] = [
    ("user", "usr_"),
    ("world", "wrld_"),
    ("avatar", "avtr_"),
    ("group", "grp_"),
    ("file", "file_"),
    ("instance", "inst_"),
];

/// `normalizeString`: strings trim, anything else stringifies then trims.
#[must_use]
pub fn normalize_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string().trim().to_owned(),
    }
}

/// `hasWorldIdPrefix`.
#[must_use]
pub fn has_world_id_prefix(value: &str) -> bool {
    value.trim().starts_with("wrld_")
}

/// `resolveWorldIdCandidate`: the first value that starts with `wrld_`.
#[must_use]
pub fn world_id_candidate(values: &[String]) -> String {
    values
        .iter()
        .map(|value| value.trim())
        .find(|value| has_world_id_prefix(value))
        .map_or_else(String::new, str::to_owned)
}

/// `isRawWorldReference`.
#[must_use]
pub fn is_raw_world_reference(value: &str) -> bool {
    !world_id_candidate(&[value.to_owned()]).is_empty()
}

/// `normalizeDisplayText`: a trimmed string, or the first usable name field of
/// an object.
#[must_use]
pub fn normalize_display_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Object(object)) => {
            let location = object.get("$location").filter(|l| l.is_object());
            let pick = |key: &str| object.get(key).filter(|v| !is_empty_value(v));
            let location_pick = |key: &str| {
                location
                    .and_then(|l| l.get(key))
                    .filter(|v| !is_empty_value(v))
            };
            if let Some(found) = [
                pick("name"),
                pick("displayName"),
                pick("worldName"),
                pick("groupName"),
                pick("shortCode"),
                location_pick("worldName"),
                location_pick("groupName"),
            ]
            .into_iter()
            .flatten()
            .next()
            {
                return normalize_display_text(Some(found));
            }
            String::new()
        }
        Some(other) => other.to_string().trim().to_owned(),
        None => String::new(),
    }
}

fn is_empty_value(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        _ => false,
    }
}

/// `resolveDisplayWorldName`: the first displayable value that is not a raw id.
#[must_use]
pub fn display_world_name(values: &[Option<&Value>]) -> String {
    for value in values {
        let normalized = normalize_display_text(*value);
        if !normalized.is_empty() && !is_raw_world_reference(&normalized) {
            return normalized;
        }
    }
    String::new()
}

/// `sourceFromFriend`: the friend object, or an empty one.
#[must_use]
pub fn source_from_friend(friend: Option<&Value>) -> Map<String, Value> {
    friend
        .filter(|f| f.is_object())
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// `resolveFriendWorldName`.
#[must_use]
pub fn friend_world_name(friend: Option<&Value>) -> String {
    let source = source_from_friend(friend);
    display_world_name(&[
        source.get("worldName"),
        source.get("world").and_then(|w| w.get("name")),
        source.get("locationName"),
    ])
}

/// `resolveFriendGroupName`.
#[must_use]
pub fn friend_group_name(friend: Option<&Value>) -> String {
    let source = source_from_friend(friend);
    let group_name = source.get("group").and_then(|g| g.get("name")).cloned();
    let group_display = source.get("group").and_then(|g| g.get("displayName")).cloned();
    let named = source.get("groupName").cloned();
    let candidates = [named, group_name, group_display];
    let found = candidates
        .iter()
        .flatten()
        .find(|value| !is_empty_value(value))
        .cloned();
    found.map_or_else(String::new, |value| normalize_display_text(Some(&value)))
}

/// `uniqueFriendsById`: de-duplicates by id, keeping friends with no id.
#[must_use]
pub fn unique_friends_by_id(friends: &[Value]) -> Vec<Value> {
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut rows = Vec::new();
    for friend in friends {
        let id = if friend.is_object() {
            normalize_string(
                friend
                    .get("id")
                    .filter(|v| !is_empty_value(v))
                    .or_else(|| friend.get("userId")),
            )
        } else {
            String::new()
        };
        if id.is_empty() {
            rows.push(friend.clone());
            continue;
        }
        if seen.contains(&id) {
            continue;
        }
        seen.insert(id);
        rows.push(friend.clone());
    }
    rows
}

/// `FriendLocationTarget`.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub raw_location: String,
    pub parsed: ParsedLocation,
    pub world_id: String,
    pub group_id: String,
    pub instance_id: String,
    pub access_type_name: String,
    pub is_offline: bool,
    pub is_private: bool,
    pub is_traveling: bool,
}

/// `locationTarget`.
#[must_use]
pub fn location_target(raw_location: &str) -> Target {
    let parsed = parse_location(raw_location);
    let world_id = if raw_location.is_empty() || parsed.is_offline || parsed.is_private {
        String::new()
    } else {
        world_id_candidate(std::slice::from_ref(&parsed.world_id))
    };
    Target {
        raw_location: raw_location.to_owned(),
        group_id: parsed.group_id.clone().unwrap_or_default(),
        instance_id: parsed.instance_id.clone(),
        access_type_name: parsed.access_type_name.clone(),
        is_offline: raw_location.is_empty() || parsed.is_offline,
        is_private: parsed.is_private,
        is_traveling: parsed.is_traveling,
        parsed,
        world_id,
    }
}

/// `isFriendInPrivateLocation`.
#[must_use]
pub fn is_in_private_location(location: &str) -> bool {
    location_target(location).is_private
}

/// `partitionFriendsByPrivateLocation`'s result.
#[derive(Debug, Clone, PartialEq)]
pub struct Partition {
    pub visible: Vec<Value>,
    pub private: Vec<Value>,
}

/// `partitionFriendsByPrivateLocation`.
#[must_use]
pub fn partition_by_private_location(
    friends: &[Value],
    local_location_of: impl Fn(&str) -> String,
) -> Partition {
    let mut partition = Partition {
        visible: Vec::new(),
        private: Vec::new(),
    };
    for friend in friends {
        let id = normalize_string(friend.get("id"));
        let location = local_location_of(&id);
        if is_in_private_location(&location) {
            partition.private.push(friend.clone());
        } else {
            partition.visible.push(friend.clone());
        }
    }
    partition
}

/// A location summary: the bold label and the muted meta line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub label: String,
    pub meta: String,
}

/// `summarizeLocation`.
#[must_use]
pub fn summarize_location(location: &str, friend: Option<&Value>) -> Summary {
    let parsed = parse_location(location);
    if location.is_empty() || parsed.is_offline {
        return Summary {
            label: "Offline".to_owned(),
            meta: String::new(),
        };
    }
    if parsed.is_private {
        return Summary {
            label: "Private".to_owned(),
            meta: String::new(),
        };
    }
    if parsed.is_traveling {
        let world = friend_world_name(friend);
        return Summary {
            label: "Traveling".to_owned(),
            meta: if world.is_empty() { location.to_owned() } else { world },
        };
    }
    let parts: Vec<String> = [
        friend_group_name(friend),
        parsed.access_type_name.clone(),
        parsed.instance_name.clone(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect();
    Summary {
        label: friend_world_name(friend),
        meta: parts.join(" · "),
    }
}

/// `resolveWorldDialogTarget`: a real instance tag, else the best world id.
#[must_use]
pub fn world_dialog_target(target: &Target) -> String {
    let raw = target.raw_location.trim();
    let parsed = &target.parsed;
    if parsed.is_real_instance && !parsed.tag.is_empty() {
        return parsed.tag.clone();
    }
    world_id_candidate(&[
        target.world_id.trim().to_owned(),
        parsed.world_id.clone(),
        raw.to_owned(),
    ])
}

/// `resolveFriendLanguageRows`: the profile language rows of a friend.
#[must_use]
pub fn language_rows(friend: Option<&Value>) -> Vec<(String, String)> {
    let Some(friend) = friend.filter(|f| f.is_object()) else {
        return Vec::new();
    };
    friend
        .get("profileLanguageTags")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let object = row.as_object()?;
                    let name = object.get("name")?.as_str()?.trim().to_owned();
                    let value = object.get("value")?.as_str()?.trim().to_owned();
                    (!name.is_empty()).then_some((name, value))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `resolveFriendStatusLabel`.
#[must_use]
pub fn status_description(friend: Option<&Value>) -> String {
    friend
        .and_then(|f| f.get("statusDescription"))
        .and_then(Value::as_str)
        .map_or_else(String::new, |text| text.trim().to_owned())
}

/// `emptyArray`.
#[must_use]
pub fn empty_array(value: Option<&Value>) -> Vec<Value> {
    value
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `dedupeById`: later entries with the same id win.
#[must_use]
pub fn dedupe_by_id(items: &[Value]) -> Vec<Value> {
    let mut order: Vec<String> = Vec::new();
    let mut by_id: std::collections::BTreeMap<String, Value> = std::collections::BTreeMap::new();
    for item in items {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if id.is_empty() {
            continue;
        }
        if !by_id.contains_key(id) {
            order.push(id.to_owned());
        }
        by_id.insert(id.to_owned(), item.clone());
    }
    order
        .into_iter()
        .filter_map(|id| by_id.remove(&id))
        .collect()
}

#[cfg(test)]
#[path = "friends_tests.rs"]
mod tests;
