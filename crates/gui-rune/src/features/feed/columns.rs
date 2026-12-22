//! The saved column layout: React's `feedColumnsConfig` JSON and the friends a
//! column's scope covers.

use serde_json::{Value, json};

use crate::feedcolumns::{self, Column, MAX_COLUMNS};
use crate::feedtime::{FriendScope, GroupSelection, RemoteFavorite};
use crate::store::Favorites;

fn selection_from(value: Option<&Value>) -> Option<GroupSelection> {
    match value? {
        Value::String(text) if text == "all" => Some(GroupSelection::All),
        Value::Array(keys) => {
            let mut out: Vec<String> = Vec::new();
            for key in keys.iter().filter_map(Value::as_str).map(str::trim) {
                if !key.is_empty() && !out.iter().any(|seen| seen == key) {
                    out.push(key.to_owned());
                }
            }
            (!out.is_empty()).then_some(GroupSelection::Groups(out))
        }
        _ => None,
    }
}

fn scope_from(value: Option<&Value>) -> FriendScope {
    let value = value.cloned().unwrap_or_default();
    let favorites = value.get("kind").and_then(Value::as_str) == Some("favorites");
    let group_keys = favorites.then(|| match value.get("groupKeys") {
        Some(Value::Array(_)) => selection_from(value.get("groupKeys"))
            .unwrap_or_else(|| GroupSelection::Groups(Vec::new())),
        _ => GroupSelection::All,
    });
    FriendScope {
        kind: if favorites { "favorites" } else { "all" }.to_owned(),
        group_keys,
        excluded_favorite_group_keys: selection_from(value.get("excludedFavoriteGroupKeys")),
    }
}

/// The preset columns that have always left favourites to the first one.
fn apply_preset_exclusion(column: &mut Column) {
    if !matches!(column.id.as_str(), "location" | "profile" | "presence")
        || column.config.friend_scope.kind != "all"
        || column.config.friend_scope.excluded_favorite_group_keys.is_some()
    {
        return;
    }
    let preset = feedcolumns::default_config().into_iter().find(|preset| preset.id == column.id);
    if let Some(preset) = preset {
        if preset.config.feed_types == column.config.feed_types {
            column.config.friend_scope = preset.config.friend_scope;
        }
    }
}

/// The stored columns, or the presets when nothing usable is stored.
pub fn parse(stored: &str) -> Vec<Column> {
    let value: Value = serde_json::from_str(stored).unwrap_or_default();
    let mut out = Vec::new();
    for (index, entry) in value.as_array().into_iter().flatten().enumerate() {
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        let types: Vec<String> = entry
            .get("feedTypes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let width = entry.get("width").map(|width| match width {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        });
        let fallback = format!("col_{index}");
        let id = text("id").map(str::trim).filter(|id| !id.is_empty()).unwrap_or(&fallback);
        let column = feedcolumns::sanitize_column(
            Some(id),
            text("title"),
            width.as_deref(),
            &types,
            scope_from(entry.get("friendScope")),
        );
        if let Some(mut column) = column {
            apply_preset_exclusion(&mut column);
            out.push(column);
        }
    }
    out.truncate(MAX_COLUMNS);
    if out.is_empty() {
        out = feedcolumns::default_config();
    }
    out
}

fn selection_to(selection: &GroupSelection) -> Value {
    match selection {
        GroupSelection::All => json!("all"),
        GroupSelection::Groups(keys) => json!(keys),
    }
}

/// The columns as React reads them back.
pub fn serialize(columns: &[Column]) -> String {
    let list: Vec<Value> = columns
        .iter()
        .map(|column| {
            let scope = &column.config.friend_scope;
            let mut scope_json = json!({ "kind": scope.kind });
            if scope.kind == "favorites" {
                let keys = scope.group_keys.as_ref().unwrap_or(&GroupSelection::All);
                scope_json["groupKeys"] = selection_to(keys);
            }
            if let Some(excluded) = &scope.excluded_favorite_group_keys {
                scope_json["excludedFavoriteGroupKeys"] = selection_to(excluded);
            }
            json!({
                "id": column.id,
                "title": column.title,
                "width": column.width,
                "friendScope": scope_json,
                "feedTypes": column.config.feed_types,
            })
        })
        .collect();
    Value::Array(list).to_string()
}

fn remote(favorites: &Favorites) -> Vec<RemoteFavorite> {
    favorites
        .remote
        .values()
        .map(|value| {
            let text = |key: &str| {
                value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
            };
            RemoteFavorite {
                group_key: text("$groupKey"),
                favorite_id: text("favoriteId"),
                kind: text("type"),
            }
        })
        .collect()
}

fn local(favorites: &Favorites) -> Vec<(String, Vec<String>)> {
    favorites
        .local_friends
        .iter()
        .map(|(group, ids)| (group.clone(), ids.clone()))
        .collect()
}

/// Who a column includes (empty for an all-friends column) and leaves out.
pub fn scope_ids(column: &Column, favorites: &Favorites) -> (Vec<String>, Vec<String>) {
    let (local, remote) = (local(favorites), remote(favorites));
    (
        feedcolumns_ids(&column.config, &local, &remote, true),
        feedcolumns_ids(&column.config, &local, &remote, false),
    )
}

fn feedcolumns_ids(
    config: &crate::feedtime::ColumnConfig,
    local: &[(String, Vec<String>)],
    remote: &[RemoteFavorite],
    included: bool,
) -> Vec<String> {
    let mut ids = if included {
        crate::feedtime::column_favorite_ids(config, local, remote)
    } else {
        crate::feedtime::column_excluded_ids(config, local, remote)
    };
    ids.sort();
    ids.dedup();
    ids
}

/// The favourite groups a column can name: VRChat's, then this machine's.
pub fn group_options(favorites: &Favorites) -> Vec<(String, String)> {
    let remote = favorites.friend_groups.iter().map(|group| {
        let label = if group.display_name.is_empty() { &group.name } else { &group.display_name };
        (group.key.clone(), label.clone())
    });
    let local = favorites.local_friends.keys().map(|name| (format!("local:{name}"), name.clone()));
    remote.chain(local).filter(|(key, _)| !key.is_empty()).collect()
}

/// The friends in the groups the feed's "favourites only" covers: the chosen
/// groups, or every group when none is chosen.
pub fn grouped_friend_ids(favorites: &Favorites, chosen: &[String]) -> Vec<String> {
    let all: Vec<String> = group_options(favorites).into_iter().map(|(key, _)| key).collect();
    let selected = if chosen.is_empty() { &all[..] } else { chosen };
    let mut ids: Vec<String> = Vec::new();
    for key in selected {
        let members = match key.strip_prefix("local:") {
            Some(name) => favorites.local_friends.get(name),
            None => favorites.friends_by_group.get(key),
        };
        ids.extend(members.into_iter().flatten().filter(|id| !id.is_empty()).cloned());
    }
    ids.sort();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_layout_round_trips_in_reacts_shape() {
        let stored = r#"[{"id":"a","title":"Mine","width":900,"friendScope":{"kind":"favorites","groupKeys":["group_1"],"excludedFavoriteGroupKeys":"all"},"feedTypes":["GPS","nope"]}]"#;
        let columns = parse(stored);
        assert_eq!(columns[0].width, 420);
        assert_eq!(columns[0].config.feed_types, ["GPS"]);
        assert_eq!(parse(&serialize(&columns)), columns);
        assert!(serialize(&columns).contains(r#""excludedFavoriteGroupKeys":"all""#));
    }

    #[test]
    fn nothing_usable_gives_the_four_presets() {
        for stored in ["[]", "junk", r#"[{"title":"x","feedTypes":[]}]"#] {
            let ids: Vec<String> = parse(stored).into_iter().map(|column| column.id).collect();
            assert_eq!(ids, ["fav", "location", "profile", "presence"]);
        }
    }

    #[test]
    fn favourites_only_covers_the_chosen_groups_or_all_of_them() {
        let mut favorites = Favorites::default();
        favorites.local_friends.insert("Close".into(), vec!["usr_b".into()]);
        favorites.friend_groups.push(crate::store::FavoriteGroup {
            key: "group_0".into(),
            ..Default::default()
        });
        favorites.friends_by_group.insert("group_0".into(), vec!["usr_a".into()]);
        assert_eq!(grouped_friend_ids(&favorites, &[]), ["usr_a", "usr_b"]);
        assert_eq!(grouped_friend_ids(&favorites, &["local:Close".into()]), ["usr_b"]);
    }
}
