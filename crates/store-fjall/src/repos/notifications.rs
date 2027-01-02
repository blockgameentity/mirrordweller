//! Notifications repository (V1, V2, AppNotificationLog) backed by
//! [`Partition::Notifications`] with O(1) ID lookup, reverse-chrono timeline
//! index, type index, and unseen index.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::keys::{
    contains_ci, parse_iso_to_ms, secondary_ts_key, secondary_ts_range, tagged_entity_key,
    tagged_ts_key, tagged_ts_prefix, tagged_ts_range, tags,
};
use crate::partition::Partition;
use crate::store::{FjallStore, Result, WriteBatch};

/// Notification storage variant matching VRCX-0's three notification tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NotificationVersion {
    V1,
    V2,
    AppLog,
}

impl NotificationVersion {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "v1",
            Self::V2 => "v2",
            Self::AppLog => "app_log",
        }
    }
}

/// Unified notification record stored in [`Partition::Notifications`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationRecord {
    pub id: String,
    pub version: Option<NotificationVersion>,
    pub seq: u64,
    pub created_at: String,
    pub created_at_ms: u64,
    pub updated_at: String,
    pub expires_at: String,
    pub notification_type: String,
    pub sender_user_id: String,
    pub sender_username: String,
    pub receiver_user_id: String,
    pub title: String,
    pub message: String,
    pub world_id: String,
    pub world_name: String,
    pub image_url: String,
    pub invite_message: String,
    pub request_message: String,
    pub response_message: String,
    pub location: String,
    pub link: String,
    pub link_text: String,
    pub data_json: String,
    pub responses_json: String,
    pub details_json: String,
    pub subject_id: String,
    pub subject_name: String,
    pub message_key: String,
    pub message_params_json: String,
    pub expired: bool,
    pub seen: bool,
}

impl NotificationRecord {
    #[must_use]
    pub fn effective_version(&self) -> NotificationVersion {
        self.version.unwrap_or(NotificationVersion::V1)
    }
}

/// Filter parameters for querying notifications newest-first.
#[derive(Debug, Clone, Default)]
pub struct NotificationQuery {
    pub types: Vec<String>,
    pub version: Option<NotificationVersion>,
    pub unseen_only: bool,
    pub from_ts_ms: Option<u64>,
    pub to_ts_ms: Option<u64>,
    pub search: String,
    pub offset: usize,
    pub limit: usize,
}

/// Typed repository backed by [`Partition::Notifications`].
pub struct NotificationsRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> NotificationsRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    fn id_key(owner: &str, id: &str) -> Vec<u8> {
        tagged_entity_key(tags::IDX_FILE, owner, id)
    }

    /// Reads a notification by ID in O(1).
    pub fn get(&self, owner: &str, id: &str) -> Result<Option<NotificationRecord>> {
        self.store
            .get_typed(Partition::Notifications, Self::id_key(owner, id))
    }

    /// Upserts a notification and keeps its timeline, type, and unseen indexes consistent.
    pub fn upsert(&self, owner: &str, mut record: NotificationRecord) -> Result<()> {
        if record.created_at_ms == 0 {
            record.created_at_ms = parse_iso_to_ms(&record.created_at);
        }
        let existing = self.get(owner, &record.id)?;
        if record.seq == 0 {
            record.seq = match &existing {
                Some(prev) if prev.seq != 0 => prev.seq,
                _ => self.store.next_live_seq()?,
            };
        }
        let mut batch = self.store.batch();
        if let Some(prev) = existing {
            Self::remove_indexes(&mut batch, owner, &prev)?;
        }
        self.write_to_batch(&mut batch, owner, &record)?;
        batch.commit()
    }

    /// Writes a notification record and all secondary indexes into `batch`.
    pub fn write_to_batch(
        &self,
        batch: &mut WriteBatch<'_>,
        owner: &str,
        record: &NotificationRecord,
    ) -> Result<()> {
        let id_bytes = record.id.as_bytes();
        let ts = record.created_at_ms;
        let seq = record.seq;
        batch.put_typed(
            Partition::Notifications,
            Self::id_key(owner, &record.id),
            record,
        )?;
        batch.put_bytes(
            Partition::Notifications,
            tagged_ts_key(tags::PRIMARY, owner, ts, seq),
            id_bytes,
        )?;
        if !record.notification_type.trim().is_empty() {
            batch.put_bytes(
                Partition::Notifications,
                secondary_ts_key(tags::IDX_TYPE, owner, &record.notification_type, ts, seq),
                id_bytes,
            )?;
        }
        if !record.seen {
            batch.put_bytes(
                Partition::Notifications,
                tagged_ts_key(tags::IDX_SEEN, owner, ts, seq),
                id_bytes,
            )?;
        }
        Ok(())
    }

    pub fn remove_indexes(
        batch: &mut WriteBatch<'_>,
        owner: &str,
        record: &NotificationRecord,
    ) -> Result<()> {
        let ts = record.created_at_ms;
        let seq = record.seq;
        batch.delete(
            Partition::Notifications,
            tagged_ts_key(tags::PRIMARY, owner, ts, seq),
        )?;
        if !record.notification_type.trim().is_empty() {
            batch.delete(
                Partition::Notifications,
                secondary_ts_key(tags::IDX_TYPE, owner, &record.notification_type, ts, seq),
            )?;
        }
        if !record.seen {
            batch.delete(
                Partition::Notifications,
                tagged_ts_key(tags::IDX_SEEN, owner, ts, seq),
            )?;
        }
        Ok(())
    }

    /// Marks a notification as seen/read (or unseen) atomically.
    pub fn mark_seen(&self, owner: &str, id: &str, seen: bool) -> Result<bool> {
        let Some(mut record) = self.get(owner, id)? else {
            return Ok(false);
        };
        if record.seen == seen {
            return Ok(true);
        }
        let mut batch = self.store.batch();
        let unseen_key = tagged_ts_key(tags::IDX_SEEN, owner, record.created_at_ms, record.seq);
        if seen {
            batch.delete(Partition::Notifications, unseen_key)?;
        } else {
            batch.put_bytes(Partition::Notifications, unseen_key, record.id.as_bytes())?;
        }
        record.seen = seen;
        batch.put_typed(Partition::Notifications, Self::id_key(owner, id), &record)?;
        batch.commit()?;
        Ok(true)
    }

    /// Marks all currently unseen notifications as seen.
    pub fn mark_all_seen(&self, owner: &str) -> Result<usize> {
        let unseen = self.store.scan_prefix_raw(
            Partition::Notifications,
            tagged_ts_prefix(tags::IDX_SEEN, owner),
        )?;
        if unseen.is_empty() {
            return Ok(0);
        }
        let mut batch = self.store.batch();
        let mut count = 0usize;
        for (unseen_key, id_bytes) in unseen {
            batch.delete(Partition::Notifications, unseen_key)?;
            if let Ok(id) = std::str::from_utf8(&id_bytes) {
                if let Some(mut rec) = self.get(owner, id)? {
                    if !rec.seen {
                        rec.seen = true;
                        batch.put_typed(Partition::Notifications, Self::id_key(owner, id), &rec)?;
                        count += 1;
                    }
                }
            }
        }
        batch.commit()?;
        Ok(count)
    }

    /// Deletes a notification and all its secondary index entries.
    pub fn delete(&self, owner: &str, id: &str) -> Result<bool> {
        let Some(record) = self.get(owner, id)? else {
            return Ok(false);
        };
        let mut batch = self.store.batch();
        Self::remove_indexes(&mut batch, owner, &record)?;
        batch.delete(Partition::Notifications, Self::id_key(owner, id))?;
        batch.commit()?;
        Ok(true)
    }

    /// Counts unseen notifications directly from the unseen index.
    pub fn count_unseen(&self, owner: &str) -> Result<usize> {
        self.store.count_prefix(
            Partition::Notifications,
            tagged_ts_prefix(tags::IDX_SEEN, owner),
        )
    }

    /// Queries notifications newest-first with type, version, seen, time, and text filters.
    pub fn query(&self, owner: &str, query: &NotificationQuery) -> Result<Vec<NotificationRecord>> {
        let limit = if query.limit == 0 { 200 } else { query.limit };
        let type_set: BTreeSet<&str> = query
            .types
            .iter()
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .collect();
        let needle = query.search.trim().to_lowercase();

        let id_rows = if query.unseen_only {
            let range = tagged_ts_range(tags::IDX_SEEN, owner, query.from_ts_ms, query.to_ts_ms);
            self.store
                .scan_range_raw(Partition::Notifications, range, None)?
        } else if type_set.len() == 1 {
            let only_type = *type_set.iter().next().unwrap();
            let range = secondary_ts_range(
                tags::IDX_TYPE,
                owner,
                only_type,
                query.from_ts_ms,
                query.to_ts_ms,
            );
            self.store
                .scan_range_raw(Partition::Notifications, range, None)?
        } else {
            let range = tagged_ts_range(tags::PRIMARY, owner, query.from_ts_ms, query.to_ts_ms);
            self.store
                .scan_range_raw(Partition::Notifications, range, None)?
        };

        let mut skipped = 0usize;
        let mut out = Vec::new();
        for (_, id_bytes) in id_rows {
            let Ok(id) = std::str::from_utf8(&id_bytes) else {
                continue;
            };
            let Some(rec) = self.get(owner, id)? else {
                continue;
            };
            if let Some(version) = query.version {
                if rec.effective_version() != version {
                    continue;
                }
            }
            if query.unseen_only && rec.seen {
                continue;
            }
            if !type_set.is_empty() && !type_set.contains(rec.notification_type.as_str()) {
                continue;
            }
            if !needle.is_empty() && !matches_notification_search(&rec, &needle) {
                continue;
            }
            if skipped < query.offset {
                skipped += 1;
                continue;
            }
            out.push(rec);
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }
}

fn matches_notification_search(rec: &NotificationRecord, needle_lower: &str) -> bool {
    contains_ci(&rec.sender_username, needle_lower)
        || contains_ci(&rec.sender_user_id, needle_lower)
        || contains_ci(&rec.title, needle_lower)
        || contains_ci(&rec.message, needle_lower)
        || contains_ci(&rec.world_name, needle_lower)
        || contains_ci(&rec.invite_message, needle_lower)
        || contains_ci(&rec.request_message, needle_lower)
        || contains_ci(&rec.response_message, needle_lower)
        || contains_ci(&rec.subject_name, needle_lower)
}
