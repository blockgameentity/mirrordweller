//! What the four favorites pages and the edit dialog are built from.

use std::collections::BTreeMap;

use serde_json::Value;
use vrcx_0_application_core::FavoriteEntityKind;
use vrcx_0_contracts::VrchatFavoriteType;

use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::{FavoriteGroup, Load};

/// Every kind, in the order of its slot in the slice.
pub const KINDS: [Kind; 3] = [Kind::Friend, Kind::World, Kind::Avatar];

#[must_use]
pub fn entity_kind(kind: Kind) -> FavoriteEntityKind {
    match kind {
        Kind::Friend => FavoriteEntityKind::Friend,
        Kind::World => FavoriteEntityKind::World,
        Kind::Avatar => FavoriteEntityKind::Avatar,
    }
}

/// Where a favorite is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Src {
    /// A VRChat favorite group.
    #[default]
    Remote,
    /// A group on this machine.
    Local,
    /// The avatars worn lately.
    History,
    /// Every friend favorite, whatever group it is in.
    All,
}

impl Src {
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::Local => "local",
            Self::History => "history",
            Self::All => "all",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "remote" => Some(Self::Remote),
            "local" => Some(Self::Local),
            "history" => Some(Self::History),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

/// The only group of the avatar history.
pub const HISTORY_KEY: &str = "local-history";

/// A group as the rail lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroupView {
    pub src: Src,
    pub key: String,
    /// The name VRChat knows the group by (`worlds1`); empty for local groups.
    pub api_name: String,
    pub label: String,
    pub count: u64,
    /// Zero when the group has no limit.
    pub capacity: u64,
    /// `public`, `friends` or `private`; empty for local groups.
    pub visibility: String,
}

impl GroupView {
    #[must_use]
    pub fn is(&self, src: Src, key: &str) -> bool {
        self.src == src && self.key == key
    }

    #[must_use]
    pub fn counted(&self) -> String {
        if self.capacity > 0 {
            format!("{}/{}", self.count, self.capacity)
        } else {
            self.count.to_string()
        }
    }

    /// The VRChat favorite type of this group.
    #[must_use]
    pub fn favorite_type(&self, kind: Kind) -> VrchatFavoriteType {
        match self.key.split(':').next() {
            Some("vrcPlusWorld") => VrchatFavoriteType::VrcPlusWorld,
            Some("world") => VrchatFavoriteType::World,
            Some("avatar") => VrchatFavoriteType::Avatar,
            Some("friend") => VrchatFavoriteType::Friend,
            _ => match kind {
                Kind::Friend => VrchatFavoriteType::Friend,
                Kind::World => VrchatFavoriteType::World,
                Kind::Avatar => VrchatFavoriteType::Avatar,
            },
        }
    }
}

/// A group kept on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalGroup {
    pub id: i64,
    pub name: String,
}

/// One kind's local favorites, as the database holds them.
#[derive(Debug, Clone, Default)]
pub struct Local {
    pub load: Load,
    pub groups: Vec<LocalGroup>,
    /// Entity ids by group id, newest first.
    pub members: BTreeMap<String, Vec<String>>,
    /// The order the user arranged by hand, by group id.
    pub custom: BTreeMap<String, Vec<String>>,
    pub generation: u64,
}

impl Local {
    #[must_use]
    pub fn members_of(&self, key: &str) -> &[String] {
        self.members.get(key).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn has(&self, key: &str, entity_id: &str) -> bool {
        self.members_of(key).iter().any(|id| id == entity_id)
    }

    #[must_use]
    pub fn contains(&self, entity_id: &str) -> bool {
        self.members.values().flatten().any(|id| id == entity_id)
    }

    #[must_use]
    pub fn all_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.members.values().flatten().cloned().collect();
        ids.sort();
        ids.dedup();
        ids
    }
}

/// What the baseline carries that the shared store drops.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub run_id: Option<u64>,
    pub visibility: BTreeMap<String, String>,
    /// Entity ids in the order they were favorited, newest first.
    pub sort_order: BTreeMap<String, usize>,
}

impl Meta {
    /// Reads the group visibility and the sort order of a baseline snapshot.
    #[must_use]
    pub fn read(snapshot: &Value, run_id: Option<u64>) -> Self {
        let mut meta = Self { run_id, ..Self::default() };
        for key in ["favoriteFriendGroups", "favoriteWorldGroups", "favoriteAvatarGroups"] {
            for group in snapshot[key].as_array().into_iter().flatten() {
                let name = group["key"].as_str().unwrap_or_default();
                let visibility = group["visibility"].as_str().unwrap_or_default();
                meta.visibility.insert(name.to_owned(), visibility.to_owned());
            }
        }
        let order = snapshot["favoritesSortOrder"].as_array().into_iter().flatten();
        for (position, id) in order.filter_map(Value::as_str).enumerate() {
            meta.sort_order.insert(id.to_owned(), position);
        }
        meta
    }
}

/// VRChat's groups of one kind, as the shared store holds them.
#[must_use]
pub fn remote_store_groups(s: &State, kind: Kind) -> &[FavoriteGroup] {
    let favorites = &s.store.favorites;
    match kind {
        Kind::Friend => &favorites.friend_groups,
        Kind::World => &favorites.world_groups,
        Kind::Avatar => &favorites.avatar_groups,
    }
}

#[must_use]
pub fn remote_groups(s: &State, kind: Kind) -> Vec<GroupView> {
    remote_store_groups(s, kind)
        .iter()
        .map(|group| {
            let tail = || group.key.rsplit(':').next().unwrap_or_default().to_owned();
            let api_name = if group.name.is_empty() { tail() } else { group.name.clone() };
            let label = if group.display_name.is_empty() {
                api_name.clone()
            } else {
                group.display_name.clone()
            };
            GroupView {
                src: Src::Remote,
                key: group.key.clone(),
                api_name,
                label,
                count: group.count,
                capacity: group.capacity,
                visibility: s
                    .features
                    .favorites
                    .meta
                    .visibility
                    .get(&group.key)
                    .cloned()
                    .unwrap_or_default(),
            }
        })
        .collect()
}

#[must_use]
pub fn local_groups(s: &State, kind: Kind) -> Vec<GroupView> {
    let local = &s.features.favorites.local[kind as usize];
    local
        .groups
        .iter()
        .map(|group| {
            let key = group.id.to_string();
            let count = local.members_of(&key).len() as u64;
            GroupView {
                src: Src::Local,
                key,
                label: group.name.clone(),
                count,
                ..GroupView::default()
            }
        })
        .collect()
}

/// VRChat's favorite record for `entity_id`.
#[must_use]
pub fn remote_entry<'a>(s: &'a State, entity_id: &str) -> Option<&'a Value> {
    s.store
        .favorites
        .remote
        .values()
        .find(|entry| entry["favoriteId"].as_str() == Some(entity_id))
}

/// The key of the group a VRChat favorite record is in.
#[must_use]
pub fn entry_group(entry: &Value) -> String {
    let key = entry["$groupKey"].as_str().unwrap_or_default();
    if !key.is_empty() {
        return key.to_owned();
    }
    let tag = entry["tags"][0].as_str().unwrap_or_default();
    let kind = entry["type"].as_str().unwrap_or_default();
    if tag.contains(':') || tag.is_empty() || kind.is_empty() {
        tag.to_owned()
    } else {
        format!("{kind}:{tag}")
    }
}

#[must_use]
pub fn visibility_label(visibility: &str) -> String {
    match visibility {
        "public" | "friends" | "private" => {
            i18n::display(&format!("view.favorite.visibility.{visibility}"))
        }
        other => other.to_owned(),
    }
}
