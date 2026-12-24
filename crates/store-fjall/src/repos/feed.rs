//! Unified feed repository backed by [`Partition::Feed`] with reverse-chronological
//! primary keys and secondary indexes by user, kind, world, and location.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::keys::{
    contains_ci, decode_ts_key_tail, parse_iso_to_ms, secondary_ts_key, secondary_ts_prefix,
    secondary_ts_range, tagged_ts_key, tagged_ts_range, tags, world_id_from_location,
};
use crate::partition::Partition;
use crate::store::{FjallStore, Result, WriteBatch};

/// Feed table family matching VRCX-0's `{user_prefix}_feed_*` tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FeedKind {
    Gps,
    Status,
    Bio,
    Avatar,
    OnlineOffline,
    SelfProfile,
    FriendLog,
}

impl FeedKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gps => "gps",
            Self::Status => "status",
            Self::Bio => "bio",
            Self::Avatar => "avatar",
            Self::OnlineOffline => "online_offline",
            Self::SelfProfile => "self_profile",
            Self::FriendLog => "friend_log",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "gps" => Some(Self::Gps),
            "status" => Some(Self::Status),
            "bio" => Some(Self::Bio),
            "avatar" => Some(Self::Avatar),
            "online_offline" | "onlineoffline" => Some(Self::OnlineOffline),
            "self_profile" | "selfprofile" => Some(Self::SelfProfile),
            "friend_log" | "friendlog" => Some(Self::FriendLog),
            _ => None,
        }
    }
}

/// Compact world-visit index entry stored inside [`Partition::Feed`]'s world index
/// so `world_friend_visits` and `world_recent_friend_counts` avoid primary lookups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldVisitIndexEntry {
    pub user_id: String,
    pub display_name: String,
    pub created_at: String,
    pub created_at_ms: u64,
    pub location: String,
    pub kind: FeedKind,
}

/// Unified typed feed record covering all VRCX-0 feed tables.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedRecord {
    pub seq: u64,
    pub kind: Option<FeedKind>,
    pub created_at: String,
    pub created_at_ms: u64,
    pub user_id: String,
    pub display_name: String,
    /// Subtype for `OnlineOffline` (`"Online"` / `"Offline"`) or `FriendLog`, or field name for `SelfProfile`.
    pub event_type: String,
    pub location: String,
    pub previous_location: String,
    pub world_name: String,
    pub group_name: String,
    pub time_ms: i64,
    pub status: String,
    pub status_description: String,
    pub previous_status: String,
    pub previous_status_description: String,
    pub bio: String,
    pub previous_bio: String,
    pub owner_id: String,
    pub avatar_name: String,
    pub avatar_image_url: String,
    pub avatar_thumbnail_url: String,
    pub previous_avatar_image_url: String,
    pub previous_avatar_thumbnail_url: String,
    pub trust_level: String,
    pub previous_trust_level: String,
    pub previous_display_name: String,
    pub friend_number: i64,
}

impl FeedRecord {
    #[must_use]
    pub fn effective_kind(&self) -> FeedKind {
        self.kind.unwrap_or(FeedKind::Gps)
    }

    #[must_use]
    pub fn is_world_visit(&self) -> bool {
        match self.effective_kind() {
            FeedKind::Gps => !world_id_from_location(&self.location).is_empty(),
            FeedKind::OnlineOffline => {
                self.event_type == "Online" && !world_id_from_location(&self.location).is_empty()
            }
            _ => false,
        }
    }
}

/// Filter & pagination options for [`FeedRepo::query`].
#[derive(Debug, Clone, Default)]
pub struct FeedQuery {
    pub kinds: Vec<FeedKind>,
    pub user_id: Option<String>,
    pub vip_list: Vec<String>,
    pub scoped_user_ids: Vec<String>,
    pub excluded_user_ids: Vec<String>,
    pub location_hidden_user_ids: Vec<String>,
    pub from_ts_ms: Option<u64>,
    pub to_ts_ms: Option<u64>,
    pub search: String,
    /// Exclusive pagination cursor `(created_at_ms, seq)` from the last item of the previous page.
    pub cursor: Option<(u64, u64)>,
    pub limit: usize,
}

/// Paginated feed query result.
#[derive(Debug, Clone, Default)]
pub struct FeedPage {
    pub items: Vec<FeedRecord>,
    pub next_cursor: Option<(u64, u64)>,
}

/// Typed repository backed by [`Partition::Feed`].
pub struct FeedRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> FeedRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    /// Appends a single feed record and maintains all secondary indexes atomically.
    pub fn append(&self, owner: &str, mut record: FeedRecord) -> Result<u64> {
        if record.created_at_ms == 0 {
            record.created_at_ms = parse_iso_to_ms(&record.created_at);
        }
        if record.seq == 0 {
            record.seq = self.store.next_live_seq()?;
        }
        let mut batch = self.store.batch();
        self.write_to_batch(&mut batch, owner, &record)?;
        batch.commit()?;
        Ok(record.seq)
    }

    /// Appends a batch of feed records atomically with all secondary indexes.
    pub fn batch_append(&self, owner: &str, records: &mut [FeedRecord]) -> Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        let needs_seq = records.iter().filter(|r| r.seq == 0).count();
        let mut next_counter = if needs_seq > 0 {
            self.store.alloc_live_seqs(needs_seq)?
        } else {
            0
        };
        let mut batch = self.store.batch();
        for record in records.iter_mut() {
            if record.created_at_ms == 0 {
                record.created_at_ms = parse_iso_to_ms(&record.created_at);
            }
            if record.seq == 0 {
                record.seq = crate::keys::live_seq(next_counter);
                next_counter += 1;
            }
            self.write_to_batch(&mut batch, owner, record)?;
        }
        batch.commit()?;
        Ok(records.len())
    }

    /// Writes a pre-sequenced feed record and all secondary indexes into `batch`.
    pub(crate) fn write_to_batch(
        &self,
        batch: &mut WriteBatch<'_>,
        owner: &str,
        record: &FeedRecord,
    ) -> Result<()> {
        let kind = record.effective_kind();
        let ts = record.created_at_ms;
        let seq = record.seq;
        let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
        batch.put_typed(Partition::Feed, &pk, record)?;

        if !record.user_id.trim().is_empty() {
            let uk = secondary_ts_key(tags::IDX_USER, owner, &record.user_id, ts, seq);
            batch.put_bytes(Partition::Feed, uk, &[])?;
        }

        let kk = secondary_ts_key(tags::IDX_KIND, owner, kind.as_str(), ts, seq);
        batch.put_bytes(Partition::Feed, kk, &[])?;

        if !record.location.trim().is_empty() {
            let lk = secondary_ts_key(tags::IDX_LOCATION, owner, &record.location, ts, seq);
            batch.put_bytes(Partition::Feed, lk, &[])?;
        }

        if record.is_world_visit() {
            let world_id = world_id_from_location(&record.location);
            if world_id.starts_with("wrld_") {
                let wk = secondary_ts_key(tags::IDX_WORLD, owner, world_id, ts, seq);
                let visit = WorldVisitIndexEntry {
                    user_id: record.user_id.clone(),
                    display_name: record.display_name.clone(),
                    created_at: record.created_at.clone(),
                    created_at_ms: ts,
                    location: record.location.clone(),
                    kind,
                };
                batch.put_typed(Partition::Feed, wk, &visit)?;
            }
        }
        Ok(())
    }

    /// Queries the feed newest-first using the narrowest available index
    /// (`user_id`, single `kind`, or primary reverse-chrono range scan).
    pub fn query(&self, owner: &str, query: &FeedQuery) -> Result<FeedPage> {
        let limit = if query.limit == 0 { 500 } else { query.limit };
        let kind_set: BTreeSet<FeedKind> = query.kinds.iter().copied().collect();
        let vip_set: BTreeSet<&str> = query.vip_list.iter().map(|s| s.as_str()).collect();
        let scoped_set: BTreeSet<&str> = query.scoped_user_ids.iter().map(|s| s.as_str()).collect();
        let excluded_set: BTreeSet<&str> =
            query.excluded_user_ids.iter().map(|s| s.as_str()).collect();
        let hidden_loc_set: BTreeSet<&str> = query
            .location_hidden_user_ids
            .iter()
            .map(|s| s.as_str())
            .collect();
        let needle = query.search.trim().to_lowercase();

        let candidates: Vec<(u64, u64, Option<FeedRecord>)> =
            if let Some(uid) = query.user_id.as_deref().filter(|s| !s.trim().is_empty()) {
                let range =
                    secondary_ts_range(tags::IDX_USER, owner, uid, query.from_ts_ms, query.to_ts_ms);
                self.store
                    .scan_range_raw(Partition::Feed, range, None)?
                    .into_iter()
                    .filter_map(|(k, _)| decode_ts_key_tail(&k).map(|(ts, seq)| (ts, seq, None)))
                    .collect()
            } else if kind_set.len() == 1 {
                let only_kind = *kind_set.iter().next().unwrap();
                let range = secondary_ts_range(
                    tags::IDX_KIND,
                    owner,
                    only_kind.as_str(),
                    query.from_ts_ms,
                    query.to_ts_ms,
                );
                self.store
                    .scan_range_raw(Partition::Feed, range, None)?
                    .into_iter()
                    .filter_map(|(k, _)| decode_ts_key_tail(&k).map(|(ts, seq)| (ts, seq, None)))
                    .collect()
            } else {
                let range = tagged_ts_range(tags::PRIMARY, owner, query.from_ts_ms, query.to_ts_ms);
                self.store
                    .scan_range_typed::<FeedRecord, _, _>(Partition::Feed, range, None)?
                    .into_iter()
                    .map(|(_, rec)| (rec.created_at_ms, rec.seq, Some(rec)))
                    .collect()
            };

        let mut skipping_cursor = query.cursor.is_some();
        let mut items = Vec::with_capacity(limit.min(64));
        let mut has_more = false;

        for (ts, seq, preloaded) in candidates {
            if skipping_cursor {
                if let Some((c_ts, c_seq)) = query.cursor {
                    if (ts, seq) == (c_ts, c_seq) {
                        skipping_cursor = false;
                        continue;
                    }
                    // If the cursor was deleted or falls strictly before this entry,
                    // stop skipping once we pass it in reverse-chrono order.
                    if ts < c_ts || (ts == c_ts && seq > c_seq) {
                        skipping_cursor = false;
                    } else {
                        continue;
                    }
                }
            }

            let rec = match preloaded {
                Some(r) => r,
                None => {
                    let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
                    let Some(r) = self.store.get_typed::<FeedRecord>(Partition::Feed, pk)? else {
                        continue;
                    };
                    r
                }
            };

            let kind = rec.effective_kind();
            if !kind_set.is_empty() && !kind_set.contains(&kind) {
                continue;
            }
            if !vip_set.is_empty() && !vip_set.contains(rec.user_id.as_str()) {
                continue;
            }
            if !scoped_set.is_empty() && !scoped_set.contains(rec.user_id.as_str()) {
                continue;
            }
            if excluded_set.contains(rec.user_id.as_str()) {
                continue;
            }
            if kind == FeedKind::Gps && hidden_loc_set.contains(rec.user_id.as_str()) {
                continue;
            }
            if !needle.is_empty() && !matches_feed_search(&rec, &needle) {
                continue;
            }

            if items.len() >= limit {
                has_more = true;
                break;
            }
            items.push(rec);
        }

        let next_cursor = if has_more {
            items.last().map(|r| (r.created_at_ms, r.seq))
        } else {
            None
        };
        Ok(FeedPage { items, next_cursor })
    }

    /// Reads world visit index entries for `world_id` newest-first.
    pub fn world_visits(
        &self,
        owner: &str,
        world_id: &str,
        since_ms: Option<u64>,
    ) -> Result<Vec<WorldVisitIndexEntry>> {
        if let Some(from_ms) = since_ms {
            let range = secondary_ts_range(tags::IDX_WORLD, owner, world_id, Some(from_ms), None);
            let rows = self
                .store
                .scan_range_typed::<WorldVisitIndexEntry, _, _>(Partition::Feed, range, None)?;
            Ok(rows.into_iter().map(|(_, v)| v).collect())
        } else {
            let rows = self.store.scan_prefix_typed::<WorldVisitIndexEntry>(
                Partition::Feed,
                secondary_ts_prefix(tags::IDX_WORLD, owner, world_id),
            )?;
            Ok(rows.into_iter().map(|(_, v)| v).collect())
        }
    }

    /// Counts all feed entries for `owner`.
    pub fn count(&self, owner: &str) -> Result<usize> {
        self.store.count_prefix(
            Partition::Feed,
            crate::keys::tagged_ts_prefix(tags::PRIMARY, owner),
        )
    }
}

fn matches_feed_search(rec: &FeedRecord, needle_lower: &str) -> bool {
    contains_ci(&rec.display_name, needle_lower)
        || contains_ci(&rec.user_id, needle_lower)
        || contains_ci(&rec.world_name, needle_lower)
        || contains_ci(&rec.location, needle_lower)
        || contains_ci(&rec.status_description, needle_lower)
        || contains_ci(&rec.bio, needle_lower)
        || contains_ci(&rec.avatar_name, needle_lower)
        || contains_ci(&rec.group_name, needle_lower)
}
