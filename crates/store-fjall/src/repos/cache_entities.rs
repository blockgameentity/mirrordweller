//! Cache and social graph repositories:
//! - [`FriendsRepo`] (`Partition::Friends`)
//! - [`WorldsRepo`] (`Partition::Worlds`)
//! - [`AvatarsRepo`] (`Partition::Avatars`)
//! - [`BrowseHistoryRepo`] (`Partition::BrowseHistory`)
//! - [`MutualGraphRepo`] (`Partition::MutualGraph`)
//! - [`ProfileBioRepo`] (`Partition::ProfileBio`)

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::keys::{
    composite_key, composite_prefix, contains_ci, entity_key, entity_prefix, parse_iso_to_ms,
    tagged_entity_key, tagged_entity_prefix, tagged_ts_key, tagged_ts_prefix, tags,
};
use crate::partition::Partition;
use crate::store::{FjallStore, Result, StoreError, WriteBatch};

// ===========================================================================
// Shared world / avatar cache entity
// ===========================================================================

/// Cached world or avatar entity matching VRCX-0's `cache_world` / `cache_avatar`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheEntityRecord {
    pub id: String,
    pub added_at: String,
    pub author_id: String,
    pub author_name: String,
    pub created_at: String,
    pub description: String,
    pub image_url: String,
    pub name: String,
    pub release_status: String,
    pub thumbnail_image_url: String,
    pub updated_at: String,
    pub version: i64,
}

// ===========================================================================
// FriendsRepo
// ===========================================================================

/// Current friend entry (`{user_prefix}_friend_log_current`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendCurrentRecord {
    pub user_id: String,
    pub display_name: String,
    pub trust_level: String,
    pub friend_number: i64,
}

/// Friend log history event (`{user_prefix}_friend_log_history`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendLogEventRecord {
    pub seq: u64,
    pub created_at: String,
    pub created_at_ms: u64,
    pub event_type: String,
    pub user_id: String,
    pub display_name: String,
    pub previous_display_name: String,
    pub trust_level: String,
    pub previous_trust_level: String,
    pub friend_number: i64,
}

const FRIEND_TAG_CURRENT: u8 = b'c';
const FRIEND_TAG_HISTORY: u8 = b'h';

/// Typed repository backed by [`Partition::Friends`].
pub struct FriendsRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> FriendsRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn upsert_current(&self, owner: &str, friend: &FriendCurrentRecord) -> Result<()> {
        self.store.put_typed(
            Partition::Friends,
            tagged_entity_key(FRIEND_TAG_CURRENT, owner, &friend.user_id),
            friend,
        )
    }

    pub fn replace_current(&self, owner: &str, friends: &[FriendCurrentRecord]) -> Result<()> {
        let mut batch = self.store.batch();
        let existing = self.store.scan_prefix_limit_raw(
            Partition::Friends,
            tagged_entity_prefix(FRIEND_TAG_CURRENT, owner),
            None,
        )?;
        for (k, _) in existing {
            batch.delete(Partition::Friends, k)?;
        }
        for friend in friends {
            batch.put_typed(
                Partition::Friends,
                tagged_entity_key(FRIEND_TAG_CURRENT, owner, &friend.user_id),
                friend,
            )?;
        }
        batch.commit()
    }

    pub fn delete_current(&self, owner: &str, user_id: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::Friends,
            &tagged_entity_key(FRIEND_TAG_CURRENT, owner, user_id),
        )
    }

    pub fn get_current(&self, owner: &str, user_id: &str) -> Result<Option<FriendCurrentRecord>> {
        self.store.get_typed(
            Partition::Friends,
            tagged_entity_key(FRIEND_TAG_CURRENT, owner, user_id),
        )
    }

    pub fn list_current(&self, owner: &str) -> Result<Vec<FriendCurrentRecord>> {
        let rows = self.store.scan_prefix_typed::<FriendCurrentRecord>(
            Partition::Friends,
            tagged_entity_prefix(FRIEND_TAG_CURRENT, owner),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn current_id_set(&self, owner: &str) -> Result<BTreeSet<String>> {
        Ok(self
            .list_current(owner)?
            .into_iter()
            .map(|f| f.user_id)
            .collect())
    }

    pub fn display_names(&self, owner: &str) -> Result<BTreeMap<String, String>> {
        Ok(self
            .list_current(owner)?
            .into_iter()
            .map(|f| (f.user_id, f.display_name))
            .collect())
    }

    pub fn append_history(&self, owner: &str, mut event: FriendLogEventRecord) -> Result<u64> {
        if event.created_at_ms == 0 {
            event.created_at_ms = parse_iso_to_ms(&event.created_at);
        }
        if event.seq == 0 {
            event.seq = self.store.next_live_seq()?;
        }
        let mut batch = self.store.batch();
        self.write_history_to_batch(&mut batch, owner, &event)?;
        batch.commit()?;
        Ok(event.seq)
    }

    pub(crate) fn write_history_to_batch(
        &self,
        batch: &mut WriteBatch<'_>,
        owner: &str,
        event: &FriendLogEventRecord,
    ) -> Result<()> {
        let key = tagged_ts_key(FRIEND_TAG_HISTORY, owner, event.created_at_ms, event.seq);
        batch.put_typed(Partition::Friends, key, event)?;
        Ok(())
    }

    pub fn query_history(
        &self,
        owner: &str,
        event_types: &[String],
        search: &str,
        limit: usize,
    ) -> Result<Vec<FriendLogEventRecord>> {
        let needle = search.trim().to_lowercase();
        let rows = self.store.scan_prefix_typed::<FriendLogEventRecord>(
            Partition::Friends,
            tagged_ts_prefix(FRIEND_TAG_HISTORY, owner),
        )?;
        let mut out = Vec::new();
        for (_, ev) in rows {
            if !event_types.is_empty() && !event_types.iter().any(|t| t == &ev.event_type) {
                continue;
            }
            if !needle.is_empty()
                && !contains_ci(&ev.display_name, &needle)
                && !contains_ci(&ev.previous_display_name, &needle)
                && !contains_ci(&ev.user_id, &needle)
            {
                continue;
            }
            out.push(ev);
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }
}

// ===========================================================================
// WorldsRepo
// ===========================================================================

/// Typed repository backed by [`Partition::Worlds`].
pub struct WorldsRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> WorldsRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn upsert(&self, entry: &CacheEntityRecord) -> Result<()> {
        if entry.id.trim().is_empty() {
            return Err(StoreError::InvalidData("world id must not be empty".into()));
        }
        self.store
            .put_typed(Partition::Worlds, entry.id.as_bytes(), entry)
    }

    pub fn upsert_many(&self, entries: &[CacheEntityRecord]) -> Result<()> {
        let mut batch = self.store.batch();
        for entry in entries {
            if entry.id.trim().is_empty() {
                continue;
            }
            batch.put_typed(Partition::Worlds, entry.id.as_bytes(), entry)?;
        }
        batch.commit()
    }

    pub fn get(&self, world_id: &str) -> Result<Option<CacheEntityRecord>> {
        self.store.get_typed(Partition::Worlds, world_id.as_bytes())
    }

    pub fn get_many(&self, world_ids: &[String]) -> Result<BTreeMap<String, CacheEntityRecord>> {
        let mut out = BTreeMap::new();
        for id in world_ids {
            if let Some(world) = self.get(id)? {
                out.insert(id.clone(), world);
            }
        }
        Ok(out)
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<CacheEntityRecord>> {
        let needle = query.trim().to_lowercase();
        let rows = self
            .store
            .scan_prefix_typed::<CacheEntityRecord>(Partition::Worlds, b"")?;
        let mut out = Vec::new();
        for (_, world) in rows {
            if needle.is_empty()
                || contains_ci(&world.name, &needle)
                || contains_ci(&world.author_name, &needle)
                || contains_ci(&world.id, &needle)
            {
                out.push(world);
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub fn delete(&self, world_id: &str) -> Result<()> {
        self.store
            .delete_bytes(Partition::Worlds, world_id.as_bytes())
    }
}

// ===========================================================================
// AvatarsRepo (cache + history + wear log + tags)
// ===========================================================================

/// Avatar usage history row (`{user_prefix}_avatar_history`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvatarHistoryRecord {
    pub avatar_id: String,
    pub created_at: String,
    pub time_ms: i64,
}

/// Avatar wear session log row (`{user_prefix}_avatar_wear_log`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvatarWearLogRecord {
    pub seq: u64,
    pub avatar_id: String,
    pub started_at: String,
    pub started_at_ms: u64,
    pub ended_at: String,
    pub ended_at_ms: u64,
    pub time_ms: i64,
}

/// Avatar tag record (`avatar_tags`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvatarTagRecord {
    pub avatar_id: String,
    pub tag: String,
    pub color: Option<String>,
}

const AVATAR_TAG_CACHE: u8 = tags::PRIMARY;
const AVATAR_TAG_HISTORY: u8 = b'h';
const AVATAR_TAG_WEAR: u8 = b'w';
const AVATAR_TAG_TAG: u8 = tags::IDX_TAG;

/// Typed repository backed by [`Partition::Avatars`].
pub struct AvatarsRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> AvatarsRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn upsert(&self, entry: &CacheEntityRecord) -> Result<()> {
        if entry.id.trim().is_empty() {
            return Err(StoreError::InvalidData(
                "avatar id must not be empty".into(),
            ));
        }
        self.store.put_typed(
            Partition::Avatars,
            tagged_entity_key(AVATAR_TAG_CACHE, "", &entry.id),
            entry,
        )
    }

    pub fn upsert_many(&self, entries: &[CacheEntityRecord]) -> Result<()> {
        let mut batch = self.store.batch();
        for entry in entries {
            if entry.id.trim().is_empty() {
                continue;
            }
            batch.put_typed(
                Partition::Avatars,
                tagged_entity_key(AVATAR_TAG_CACHE, "", &entry.id),
                entry,
            )?;
        }
        batch.commit()
    }

    pub fn get(&self, avatar_id: &str) -> Result<Option<CacheEntityRecord>> {
        self.store.get_typed(
            Partition::Avatars,
            tagged_entity_key(AVATAR_TAG_CACHE, "", avatar_id),
        )
    }

    pub fn remove(&self, avatar_id: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::Avatars,
            &tagged_entity_key(AVATAR_TAG_CACHE, "", avatar_id),
        )
    }

    pub fn list(&self) -> Result<Vec<CacheEntityRecord>> {
        let rows = self.store.scan_prefix_typed::<CacheEntityRecord>(
            Partition::Avatars,
            tagged_entity_prefix(AVATAR_TAG_CACHE, ""),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn upsert_history(&self, owner: &str, record: &AvatarHistoryRecord) -> Result<()> {
        self.store.put_typed(
            Partition::Avatars,
            tagged_entity_key(AVATAR_TAG_HISTORY, owner, &record.avatar_id),
            record,
        )
    }

    pub fn list_history(&self, owner: &str) -> Result<Vec<AvatarHistoryRecord>> {
        let rows = self.store.scan_prefix_typed::<AvatarHistoryRecord>(
            Partition::Avatars,
            tagged_entity_prefix(AVATAR_TAG_HISTORY, owner),
        )?;
        let mut out: Vec<_> = rows.into_iter().map(|(_, v)| v).collect();
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(out)
    }

    pub fn append_wear_log(&self, owner: &str, mut record: AvatarWearLogRecord) -> Result<u64> {
        if record.ended_at_ms == 0 {
            record.ended_at_ms = parse_iso_to_ms(&record.ended_at);
        }
        if record.started_at_ms == 0 {
            record.started_at_ms = parse_iso_to_ms(&record.started_at);
        }
        if record.seq == 0 {
            record.seq = self.store.next_live_seq()?;
        }
        let key = tagged_ts_key(AVATAR_TAG_WEAR, owner, record.ended_at_ms, record.seq);
        self.store.put_typed(Partition::Avatars, key, &record)?;
        Ok(record.seq)
    }

    pub fn list_wear_log(&self, owner: &str, limit: usize) -> Result<Vec<AvatarWearLogRecord>> {
        let rows = self.store.scan_prefix_limit::<AvatarWearLogRecord>(
            Partition::Avatars,
            tagged_ts_prefix(AVATAR_TAG_WEAR, owner),
            limit,
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn set_tag(&self, record: &AvatarTagRecord) -> Result<()> {
        self.store.put_typed(
            Partition::Avatars,
            composite_key(AVATAR_TAG_TAG, "", &record.avatar_id, &record.tag),
            record,
        )
    }

    pub fn remove_tag(&self, avatar_id: &str, tag: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::Avatars,
            &composite_key(AVATAR_TAG_TAG, "", avatar_id, tag),
        )
    }

    pub fn get_tags(&self, avatar_id: &str) -> Result<Vec<AvatarTagRecord>> {
        let rows = self.store.scan_prefix_typed::<AvatarTagRecord>(
            Partition::Avatars,
            composite_prefix(AVATAR_TAG_TAG, "", avatar_id),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn list_all_tags(&self) -> Result<Vec<AvatarTagRecord>> {
        let rows = self.store.scan_prefix_typed::<AvatarTagRecord>(
            Partition::Avatars,
            tagged_entity_prefix(AVATAR_TAG_TAG, ""),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn distinct_tags(&self) -> Result<Vec<String>> {
        let tags: BTreeSet<String> = self.list_all_tags()?.into_iter().map(|t| t.tag).collect();
        Ok(tags.into_iter().collect())
    }
}

// ===========================================================================
// BrowseHistoryRepo
// ===========================================================================

/// Entity kind stored in browse history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BrowseHistoryKind {
    User,
    World,
    Avatar,
    Group,
}

impl BrowseHistoryKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::World => "world",
            Self::Avatar => "avatar",
            Self::Group => "group",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "user" => Some(Self::User),
            "world" => Some(Self::World),
            "avatar" => Some(Self::Avatar),
            "group" => Some(Self::Group),
            _ => None,
        }
    }
}

/// Browse history entry matching VRCX-0's `browse_history` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseHistoryRecord {
    pub owner_user_id: String,
    pub entity_kind: BrowseHistoryKind,
    pub entity_id: String,
    pub title: String,
    pub image_url: String,
    pub first_viewed_at: String,
    pub last_viewed_at: String,
    pub last_viewed_at_ms: u64,
    pub view_count: i64,
}

/// Typed repository backed by [`Partition::BrowseHistory`].
pub struct BrowseHistoryRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> BrowseHistoryRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn record(&self, mut entry: BrowseHistoryRecord) -> Result<BrowseHistoryRecord> {
        if entry.last_viewed_at_ms == 0 {
            entry.last_viewed_at_ms = parse_iso_to_ms(&entry.last_viewed_at);
        }
        let pk = composite_key(
            tags::PRIMARY,
            &entry.owner_user_id,
            entry.entity_kind.as_str(),
            &entry.entity_id,
        );
        if let Some(existing) = self
            .store
            .get_typed::<BrowseHistoryRecord>(Partition::BrowseHistory, &pk)?
        {
            entry.first_viewed_at = existing.first_viewed_at;
            if entry.view_count <= existing.view_count {
                entry.view_count = existing.view_count + 1;
            }
        } else if entry.view_count <= 0 {
            entry.view_count = 1;
        }
        self.store
            .put_typed(Partition::BrowseHistory, &pk, &entry)?;
        Ok(entry)
    }

    pub fn put_exact(&self, mut entry: BrowseHistoryRecord) -> Result<()> {
        if entry.last_viewed_at_ms == 0 {
            entry.last_viewed_at_ms = parse_iso_to_ms(&entry.last_viewed_at);
        }
        let pk = composite_key(
            tags::PRIMARY,
            &entry.owner_user_id,
            entry.entity_kind.as_str(),
            &entry.entity_id,
        );
        self.store.put_typed(Partition::BrowseHistory, &pk, &entry)
    }

    pub fn query(
        &self,
        owner: &str,
        kind: Option<BrowseHistoryKind>,
        search: &str,
        limit: usize,
    ) -> Result<Vec<BrowseHistoryRecord>> {
        let prefix = match kind {
            Some(k) => composite_prefix(tags::PRIMARY, owner, k.as_str()),
            None => tagged_entity_prefix(tags::PRIMARY, owner),
        };
        let needle = search.trim().to_lowercase();
        let rows = self
            .store
            .scan_prefix_typed::<BrowseHistoryRecord>(Partition::BrowseHistory, prefix)?;
        let mut out: Vec<_> = rows
            .into_iter()
            .map(|(_, v)| v)
            .filter(|item| {
                needle.is_empty()
                    || contains_ci(&item.title, &needle)
                    || contains_ci(&item.entity_id, &needle)
            })
            .collect();
        out.sort_by(|a, b| {
            b.last_viewed_at_ms
                .cmp(&a.last_viewed_at_ms)
                .then_with(|| b.last_viewed_at.cmp(&a.last_viewed_at))
                .then_with(|| a.entity_id.cmp(&b.entity_id))
        });
        out.truncate(limit);
        Ok(out)
    }

    pub fn delete(&self, owner: &str, kind: BrowseHistoryKind, entity_id: &str) -> Result<()> {
        let pk = composite_key(tags::PRIMARY, owner, kind.as_str(), entity_id);
        self.store.delete_bytes(Partition::BrowseHistory, &pk)
    }

    pub fn clear(&self, owner: &str) -> Result<usize> {
        self.store.delete_prefix(
            Partition::BrowseHistory,
            tagged_entity_prefix(tags::PRIMARY, owner),
        )
    }
}

// ===========================================================================
// MutualGraphRepo
// ===========================================================================

/// Mutual graph metadata per friend (`{user_prefix}_mutual_graph_meta`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MutualGraphMetaRecord {
    pub friend_id: String,
    pub last_fetched_at: String,
    pub opted_out: bool,
    pub total_count: Option<i64>,
}

/// Snapshot of an owner's mutual graph.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MutualGraphSnapshot {
    pub friends: Vec<String>,
    pub links: BTreeMap<String, Vec<String>>,
    pub meta: Vec<MutualGraphMetaRecord>,
}

const MG_TAG_FRIEND: u8 = b'f';
const MG_TAG_LINK: u8 = b'l';
const MG_TAG_META: u8 = b'm';

/// Typed repository backed by [`Partition::MutualGraph`].
pub struct MutualGraphRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> MutualGraphRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn add_friend(&self, owner: &str, friend_id: &str) -> Result<()> {
        self.store.put_bytes(
            Partition::MutualGraph,
            &tagged_entity_key(MG_TAG_FRIEND, owner, friend_id),
            &[],
        )
    }

    pub fn put_link(&self, owner: &str, friend_id: &str, mutual_id: &str) -> Result<()> {
        self.store.put_bytes(
            Partition::MutualGraph,
            &composite_key(MG_TAG_LINK, owner, friend_id, mutual_id),
            &[],
        )
    }

    pub fn put_meta(&self, owner: &str, meta: &MutualGraphMetaRecord) -> Result<()> {
        self.store.put_typed(
            Partition::MutualGraph,
            tagged_entity_key(MG_TAG_META, owner, &meta.friend_id),
            meta,
        )
    }

    pub fn replace_friend_links(
        &self,
        owner: &str,
        friend_id: &str,
        mutual_ids: &[String],
        meta: &MutualGraphMetaRecord,
    ) -> Result<()> {
        let mut batch = self.store.batch();
        let old = self.store.scan_prefix_raw(
            Partition::MutualGraph,
            composite_prefix(MG_TAG_LINK, owner, friend_id),
        )?;
        for (k, _) in old {
            batch.delete(Partition::MutualGraph, k)?;
        }
        batch.put_bytes(
            Partition::MutualGraph,
            tagged_entity_key(MG_TAG_FRIEND, owner, friend_id),
            [],
        )?;
        for mutual_id in mutual_ids {
            batch.put_bytes(
                Partition::MutualGraph,
                composite_key(MG_TAG_LINK, owner, friend_id, mutual_id),
                [],
            )?;
        }
        batch.put_typed(
            Partition::MutualGraph,
            tagged_entity_key(MG_TAG_META, owner, friend_id),
            meta,
        )?;
        batch.commit()
    }

    pub fn snapshot(&self, owner: &str) -> Result<MutualGraphSnapshot> {
        let friend_prefix = tagged_entity_prefix(MG_TAG_FRIEND, owner);
        let friends = self
            .store
            .scan_prefix_raw(Partition::MutualGraph, &friend_prefix)?
            .into_iter()
            .filter_map(|(k, _)| {
                k.strip_prefix(friend_prefix.as_slice())
                    .and_then(|rest| std::str::from_utf8(rest).ok().map(str::to_owned))
            })
            .collect();

        let link_prefix = tagged_entity_prefix(MG_TAG_LINK, owner);
        let mut links: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, _) in self
            .store
            .scan_prefix_raw(Partition::MutualGraph, &link_prefix)?
        {
            if let Some(rest) = k.strip_prefix(link_prefix.as_slice()) {
                if let Some(pos) = rest.iter().position(|&b| b == 0) {
                    if let (Ok(fid), Ok(mid)) = (
                        std::str::from_utf8(&rest[..pos]),
                        std::str::from_utf8(&rest[pos + 1..]),
                    ) {
                        links
                            .entry(fid.to_owned())
                            .or_default()
                            .push(mid.to_owned());
                    }
                }
            }
        }

        let meta = self
            .store
            .scan_prefix_typed::<MutualGraphMetaRecord>(
                Partition::MutualGraph,
                tagged_entity_prefix(MG_TAG_META, owner),
            )?
            .into_iter()
            .map(|(_, v)| v)
            .collect();

        Ok(MutualGraphSnapshot {
            friends,
            links,
            meta,
        })
    }
}

// ===========================================================================
// ProfileBioRepo
// ===========================================================================

/// Cached profile bio entry (`{user_prefix}_profile_bio`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileBioRecord {
    pub user_id: String,
    pub bio: String,
    pub bio_links: Vec<String>,
    pub checked_at: String,
}

/// Typed repository backed by [`Partition::ProfileBio`].
pub struct ProfileBioRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> ProfileBioRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn get(&self, owner: &str, user_id: &str) -> Result<Option<ProfileBioRecord>> {
        self.store
            .get_typed(Partition::ProfileBio, entity_key(owner, user_id))
    }

    pub fn upsert(&self, owner: &str, record: &ProfileBioRecord) -> Result<()> {
        self.store.put_typed(
            Partition::ProfileBio,
            entity_key(owner, &record.user_id),
            record,
        )
    }

    pub fn list(&self, owner: &str) -> Result<Vec<ProfileBioRecord>> {
        let rows = self
            .store
            .scan_prefix_typed::<ProfileBioRecord>(Partition::ProfileBio, entity_prefix(owner))?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn next_stale_friend(&self, owner: &str, friend_ids: &[String]) -> Result<Option<String>> {
        let mut oldest: Option<(String, String)> = None;
        for fid in friend_ids {
            match self.get(owner, fid)? {
                None => return Ok(Some(fid.clone())),
                Some(rec) => {
                    let is_older = match &oldest {
                        None => true,
                        Some((best_ts, _)) => rec.checked_at < *best_ts,
                    };
                    if is_older {
                        oldest = Some((rec.checked_at, fid.clone()));
                    }
                }
            }
        }
        Ok(oldest.map(|(_, id)| id))
    }
}
