//! What the VRChat and avatar provider answers mean.

use std::collections::HashSet;

use serde_json::Value;

use crate::searchpage::WorldCategory;

/// An ordering the world search offers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub spec: WorldCategory,
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn number(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(0)
}

/// The `dynamicWorldRows` of VRChat's configuration.
pub fn categories(config: &Value) -> Vec<Category> {
    let Some(rows) = config.get("dynamicWorldRows").and_then(Value::as_array) else {
        return Vec::new();
    };
    rows.iter()
        .map(|row| {
            let field = |key: &str| {
                row.get(key)
                    .and_then(|v| v.as_str().map(str::to_owned).or_else(|| v.as_i64().map(|n| n.to_string())))
                    .filter(|v| !v.is_empty())
            };
            Category {
                name: field("name").unwrap_or_default(),
                spec: WorldCategory {
                    index: field("index"),
                    sort_heading: field("sortHeading"),
                    sort_order: field("sortOrder"),
                    sort_ownership: field("sortOwnership"),
                    tag: field("tag"),
                },
            }
        })
        .collect()
}

/// The rows of an answer, each id once.
pub fn unique(rows: Vec<Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    rows.into_iter()
        .filter(|row| {
            let id = text(row, "id");
            id.is_empty() || seen.insert(id.to_owned())
        })
        .collect()
}

/// Short text searches nearly everything, which providers refuse. CJK and
/// other non-ASCII text says more for each character.
pub fn long_enough_for_avatars(query: &str) -> bool {
    let weight: usize = query.trim().chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    weight >= 3
}

/// Providers spell the same fields their own way.
pub fn avatar(row: &Value) -> Value {
    let mut out = row.as_object().cloned().unwrap_or_default();
    for (name, keys) in [
        ("id", &["id", "Id", "_id", "avatarId", "AvatarId"][..]),
        ("name", &["name", "Name"]),
        ("description", &["description", "Description"]),
        ("authorId", &["authorId", "AuthorId", "author_id"]),
        ("authorName", &["authorName", "AuthorName", "author_name"]),
        ("imageUrl", &["imageUrl", "ImageUrl", "image_url"]),
        ("thumbnailImageUrl", &["thumbnailImageUrl", "ThumbnailImageUrl", "thumbnail_image_url"]),
        ("releaseStatus", &["releaseStatus", "ReleaseStatus", "release_status"]),
    ] {
        let found = keys.iter().find_map(|key| row.get(key).filter(|v| !v.is_null())).cloned();
        if let Some(found) = found {
            out.insert(name.to_owned(), found);
        }
    }
    out.entry("releaseStatus".to_owned()).or_insert_with(|| Value::from("public"));
    Value::Object(out)
}

fn tags(user: &Value) -> impl Iterator<Item = &str> {
    user.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
}

/// The key in [`crate::trust::TRUST_COLORS`] for a user, from their tags.
pub fn trust_key(user: &Value) -> &'static str {
    let has = |tag: &str| tags(user).any(|t| t == tag);
    let developer = text(user, "developerType");
    if (!developer.is_empty() && developer != "none") || has("admin_moderator") {
        "vip"
    } else if has("system_troll") || has("system_probable_troll") {
        "troll"
    } else if has("system_trust_veteran") {
        "veteran"
    } else if has("system_trust_trusted") {
        "trusted"
    } else if has("system_trust_known") {
        "known"
    } else if has("system_trust_basic") {
        "basic"
    } else {
        "untrusted"
    }
}

/// The names of the languages in a user's tags.
pub fn languages(user: &Value) -> Vec<&'static str> {
    tags(user)
        .filter_map(|tag| tag.strip_prefix("language_"))
        .filter_map(|code| {
            crate::trust::LANGUAGE_NAMES.iter().find(|(c, _)| *c == code).map(|(_, name)| *name)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn avatar_text_is_weighed_by_alphabet() {
        assert!(!long_enough_for_avatars("ab"));
        assert!(long_enough_for_avatars("abc"));
        assert!(!long_enough_for_avatars("猫"));
        assert!(long_enough_for_avatars("猫a"));
    }

    #[test]
    fn provider_spellings_are_unified() {
        let row = avatar(&json!({ "AvatarId": "avtr_1", "Name": "Cat", "image_url": "u" }));
        assert_eq!(text(&row, "id"), "avtr_1");
        assert_eq!(text(&row, "name"), "Cat");
        assert_eq!(text(&row, "imageUrl"), "u");
        assert_eq!(text(&row, "releaseStatus"), "public");
    }

    #[test]
    fn the_highest_trust_tag_wins() {
        let user = json!({ "tags": ["system_trust_basic", "system_trust_trusted"] });
        assert_eq!(trust_key(&user), "trusted");
        assert_eq!(trust_key(&json!({ "developerType": "internal" })), "vip");
        assert_eq!(trust_key(&json!({})), "untrusted");
    }

    #[test]
    fn repeated_ids_are_dropped() {
        let rows = vec![json!({ "id": "a" }), json!({ "id": "a" }), json!({ "id": "b" })];
        assert_eq!(unique(rows).len(), 2);
    }
}
