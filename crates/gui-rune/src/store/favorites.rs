//! Favourite friends, worlds and avatars, on VRChat and on this machine.

use std::collections::BTreeMap;

use serde_json::Value;

use super::Load;

/// A favourite group, as `FavoriteGroupOutput` carries it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FavoriteGroup {
    pub key: String,
    pub name: String,
    pub display_name: String,
    pub count: u64,
    pub capacity: u64,
}

/// The mirror of `FavoriteBaselineSnapshot`.
#[derive(Debug, Clone, Default)]
pub struct Favorites {
    pub load: Load,
    pub run_id: u64,
    pub friend_ids: Vec<String>,
    pub world_ids: Vec<String>,
    pub avatar_ids: Vec<String>,
    pub friend_groups: Vec<FavoriteGroup>,
    pub world_groups: Vec<FavoriteGroup>,
    pub avatar_groups: Vec<FavoriteGroup>,
    pub friends_by_group: BTreeMap<String, Vec<String>>,
    pub worlds_by_group: BTreeMap<String, Vec<String>>,
    pub local_friends: BTreeMap<String, Vec<String>>,
    pub local_avatars: BTreeMap<String, Vec<String>>,
    /// VRChat's favourite objects, by the id of what they point at.
    pub remote: BTreeMap<String, Value>,
    /// Bumped on every change, for a page that caches details beside this.
    pub revision: u64,
}

impl Favorites {
    /// Reads a baseline snapshot.
    #[must_use]
    pub fn from_snapshot(snapshot: &Value, run_id: u64) -> Self {
        let read = |key: &str| snapshot.get(key).cloned().unwrap_or_default();
        Self {
            load: Load::Ready,
            run_id,
            friend_ids: decode(read("favoriteFriendIds")),
            world_ids: decode(read("favoriteWorldIds")),
            avatar_ids: decode(read("favoriteAvatarIds")),
            friend_groups: groups(&read("favoriteFriendGroups")),
            world_groups: groups(&read("favoriteWorldGroups")),
            avatar_groups: groups(&read("favoriteAvatarGroups")),
            friends_by_group: decode(read("groupedFavoriteFriendIdsByGroupKey")),
            worlds_by_group: decode(read("groupedFavoriteWorldIdsByGroupKey")),
            local_friends: decode(read("localFriendFavorites")),
            local_avatars: decode(read("localAvatarFavorites")),
            remote: decode(read("remoteFavoritesById")),
            revision: 0,
        }
    }

    /// Whether `user_id` is a favourite on VRChat or on this machine.
    #[must_use]
    pub fn is_friend_favorite(&self, user_id: &str) -> bool {
        self.friend_ids.iter().any(|id| id == user_id)
            || self.local_friends.values().flatten().any(|id| id == user_id)
    }
}

fn decode<T: serde::de::DeserializeOwned + Default>(value: Value) -> T {
    serde_json::from_value(value).unwrap_or_default()
}

fn groups(value: &Value) -> Vec<FavoriteGroup> {
    let text = |group: &Value, key: &str| {
        group.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
    };
    let number = |group: &Value, key: &str| group.get(key).and_then(Value::as_u64).unwrap_or(0);
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|group| FavoriteGroup {
            key: text(group, "key"),
            name: text(group, "name"),
            display_name: text(group, "displayName"),
            count: number(group, "count"),
            capacity: number(group, "capacity"),
        })
        .collect()
}
