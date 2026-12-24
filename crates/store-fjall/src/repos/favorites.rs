//! Local favorites (groups, items, custom ordering) and saved group collections.

use serde::{Deserialize, Serialize};

use crate::keys::{tagged_entity_key, tagged_entity_prefix};
use crate::partition::Partition;
use crate::store::{FjallStore, Result, StoreError};

const TAG_GROUP: u8 = b'g';
const TAG_ITEM: u8 = b'i';
const TAG_COLLECTION: u8 = b'c';
const NEXT_GROUP_ID_META: &[u8] = b"favorites_next_group_id";
const NEXT_ITEM_ID_META: &[u8] = b"favorites_next_item_id";

/// Favorite entity kind matching VRCX-0's local favorites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FavoriteKind {
    Friend,
    World,
    Avatar,
    Group,
    Print,
}

impl FavoriteKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Friend => "friend",
            Self::World => "world",
            Self::Avatar => "avatar",
            Self::Group => "group",
            Self::Print => "print",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "friend" => Some(Self::Friend),
            "world" => Some(Self::World),
            "avatar" => Some(Self::Avatar),
            "group" => Some(Self::Group),
            "print" => Some(Self::Print),
            _ => None,
        }
    }
}

/// Local favorite group (`vrcx0_favorite_group`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteGroupRecord {
    pub id: i64,
    pub kind: FavoriteKind,
    pub owner_scope: String,
    pub name: String,
    pub sort_order: i64,
    pub created_at: String,
}

/// Local favorite item (`vrcx0_favorite_item`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteItemRecord {
    pub id: i64,
    pub group_id: i64,
    pub entity_id: String,
    pub sort_order: Option<i64>,
    pub created_at: String,
}

/// Saved group favorite collection (`favorite_group_collection`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGroupCollectionRecord {
    pub id: String,
    pub owner_scope: String,
    pub name: String,
    pub group_ids: Vec<String>,
    pub created_at: String,
}

/// Typed repository backed by [`Partition::Favorites`].
pub struct FavoritesRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> FavoritesRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    fn alloc_id(&self, meta_key: &[u8]) -> Result<i64> {
        let current = self
            .store
            .get_bytes(Partition::Meta, meta_key)?
            .and_then(|b| b.as_slice().try_into().ok())
            .map(i64::from_be_bytes)
            .unwrap_or(1);
        self.store
            .put_bytes(Partition::Meta, meta_key, &(current + 1).to_be_bytes())?;
        Ok(current)
    }

    fn bump_id_above(&self, meta_key: &[u8], seen: i64) -> Result<()> {
        let current = self
            .store
            .get_bytes(Partition::Meta, meta_key)?
            .and_then(|b| b.as_slice().try_into().ok())
            .map(i64::from_be_bytes)
            .unwrap_or(1);
        if seen >= current {
            self.store
                .put_bytes(Partition::Meta, meta_key, &(seen + 1).to_be_bytes())?;
        }
        Ok(())
    }

    fn group_key(id: i64) -> Vec<u8> {
        tagged_entity_key(TAG_GROUP, "", &format!("{id:020}"))
    }

    fn item_key(group_id: i64, entity_id: &str) -> Vec<u8> {
        tagged_entity_key(TAG_ITEM, &format!("{group_id:020}"), entity_id)
    }

    fn item_prefix(group_id: i64) -> Vec<u8> {
        tagged_entity_prefix(TAG_ITEM, &format!("{group_id:020}"))
    }

    // --- Favorite groups ---

    pub fn upsert_group(&self, group: &FavoriteGroupRecord) -> Result<()> {
        self.bump_id_above(NEXT_GROUP_ID_META, group.id)?;
        self.store
            .put_typed(Partition::Favorites, Self::group_key(group.id), group)
    }

    pub fn create_group(
        &self,
        owner_scope: &str,
        kind: FavoriteKind,
        name: &str,
        created_at: &str,
    ) -> Result<FavoriteGroupRecord> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StoreError::InvalidData(
                "favorite group name must not be empty".into(),
            ));
        }
        let existing = self.list_groups(owner_scope, kind)?;
        if let Some(found) = existing.iter().find(|g| g.name == trimmed) {
            return Ok(found.clone());
        }
        let sort_order = existing.iter().map(|g| g.sort_order).max().unwrap_or(-1) + 1;
        let id = self.alloc_id(NEXT_GROUP_ID_META)?;
        let record = FavoriteGroupRecord {
            id,
            kind,
            owner_scope: owner_scope.trim().to_owned(),
            name: trimmed.to_owned(),
            sort_order,
            created_at: created_at.to_owned(),
        };
        self.upsert_group(&record)?;
        Ok(record)
    }

    pub fn list_groups(
        &self,
        owner_scope: &str,
        kind: FavoriteKind,
    ) -> Result<Vec<FavoriteGroupRecord>> {
        let scope = owner_scope.trim();
        let rows = self.store.scan_prefix_typed::<FavoriteGroupRecord>(
            Partition::Favorites,
            tagged_entity_prefix(TAG_GROUP, ""),
        )?;
        let mut out: Vec<_> = rows
            .into_iter()
            .map(|(_, g)| g)
            .filter(|g| g.kind == kind && (g.owner_scope.is_empty() || g.owner_scope == scope))
            .collect();
        out.sort_by(|a, b| {
            a.owner_scope
                .is_empty()
                .cmp(&b.owner_scope.is_empty())
                .then_with(|| a.sort_order.cmp(&b.sort_order))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    pub fn delete_group(&self, group_id: i64) -> Result<()> {
        let mut batch = self.store.batch();
        let items = self
            .store
            .scan_prefix_raw(Partition::Favorites, Self::item_prefix(group_id))?;
        for (k, _) in items {
            batch.delete(Partition::Favorites, k)?;
        }
        batch.delete(Partition::Favorites, Self::group_key(group_id))?;
        batch.commit()
    }

    // --- Favorite items ---

    /// Upserts a local favorite item idempotently.
    pub fn upsert_local(&self, item: &FavoriteItemRecord) -> Result<()> {
        self.bump_id_above(NEXT_ITEM_ID_META, item.id)?;
        self.store.put_typed(
            Partition::Favorites,
            Self::item_key(item.group_id, &item.entity_id),
            item,
        )
    }

    pub fn add_item(
        &self,
        group_id: i64,
        entity_id: &str,
        created_at: &str,
    ) -> Result<FavoriteItemRecord> {
        let key = Self::item_key(group_id, entity_id);
        if let Some(existing) = self
            .store
            .get_typed::<FavoriteItemRecord>(Partition::Favorites, &key)?
        {
            return Ok(existing);
        }
        let id = self.alloc_id(NEXT_ITEM_ID_META)?;
        let record = FavoriteItemRecord {
            id,
            group_id,
            entity_id: entity_id.to_owned(),
            sort_order: None,
            created_at: created_at.to_owned(),
        };
        self.store
            .put_typed(Partition::Favorites, key, &record)?;
        Ok(record)
    }

    pub fn remove_item(&self, group_id: i64, entity_id: &str) -> Result<()> {
        self.store
            .delete_bytes(Partition::Favorites, &Self::item_key(group_id, entity_id))
    }

    pub fn list_items(&self, group_id: i64) -> Result<Vec<FavoriteItemRecord>> {
        let rows = self.store.scan_prefix_typed::<FavoriteItemRecord>(
            Partition::Favorites,
            Self::item_prefix(group_id),
        )?;
        let mut out: Vec<_> = rows.into_iter().map(|(_, v)| v).collect();
        out.sort_by(|a, b| {
            let ao = a.sort_order.unwrap_or(i64::MAX);
            let bo = b.sort_order.unwrap_or(i64::MAX);
            ao.cmp(&bo)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    pub fn move_item(
        &self,
        from_group_id: i64,
        to_group_id: i64,
        entity_id: &str,
        created_at: &str,
    ) -> Result<()> {
        let mut batch = self.store.batch();
        batch.delete(
            Partition::Favorites,
            Self::item_key(from_group_id, entity_id),
        )?;
        let id = self.alloc_id(NEXT_ITEM_ID_META)?;
        let record = FavoriteItemRecord {
            id,
            group_id: to_group_id,
            entity_id: entity_id.to_owned(),
            sort_order: None,
            created_at: created_at.to_owned(),
        };
        batch.put_typed(
            Partition::Favorites,
            Self::item_key(to_group_id, entity_id),
            &record,
        )?;
        batch.commit()
    }

    // --- Saved group favorite collections ---

    pub fn upsert_saved_group_collection(
        &self,
        collection: &SavedGroupCollectionRecord,
    ) -> Result<()> {
        self.store.put_typed(
            Partition::Favorites,
            tagged_entity_key(TAG_COLLECTION, &collection.owner_scope, &collection.id),
            collection,
        )
    }

    pub fn delete_saved_group_collection(&self, owner_scope: &str, id: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::Favorites,
            &tagged_entity_key(TAG_COLLECTION, owner_scope, id),
        )
    }

    pub fn list_saved_group_collections(
        &self,
        owner_scope: &str,
    ) -> Result<Vec<SavedGroupCollectionRecord>> {
        let rows = self
            .store
            .scan_prefix_typed::<SavedGroupCollectionRecord>(
                Partition::Favorites,
                tagged_entity_prefix(TAG_COLLECTION, owner_scope),
            )?;
        let mut out: Vec<_> = rows.into_iter().map(|(_, v)| v).collect();
        out.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
        Ok(out)
    }

    pub fn add_group_to_collection(
        &self,
        owner_scope: &str,
        collection_id: &str,
        group_id: &str,
    ) -> Result<()> {
        let key = tagged_entity_key(TAG_COLLECTION, owner_scope, collection_id);
        let Some(mut col) = self
            .store
            .get_typed::<SavedGroupCollectionRecord>(Partition::Favorites, &key)?
        else {
            return Err(StoreError::InvalidData(
                "saved group collection not found".into(),
            ));
        };
        if !col.group_ids.iter().any(|g| g == group_id) {
            col.group_ids.push(group_id.to_owned());
            self.store
                .put_typed(Partition::Favorites, &key, &col)?;
        }
        Ok(())
    }

    pub fn remove_group_from_collection(
        &self,
        owner_scope: &str,
        collection_id: &str,
        group_id: &str,
    ) -> Result<()> {
        let key = tagged_entity_key(TAG_COLLECTION, owner_scope, collection_id);
        if let Some(mut col) = self
            .store
            .get_typed::<SavedGroupCollectionRecord>(Partition::Favorites, &key)?
        {
            col.group_ids.retain(|g| g != group_id);
            self.store
                .put_typed(Partition::Favorites, &key, &col)?;
        }
        Ok(())
    }
}
