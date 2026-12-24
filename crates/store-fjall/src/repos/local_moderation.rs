//! Local moderation (block/mute) repository backed by [`Partition::LocalModeration`].

use serde::{Deserialize, Serialize};

use crate::keys::{entity_key, entity_prefix};
use crate::partition::Partition;
use crate::store::{FjallStore, Result};

/// Per-owner local moderation record (`{user_prefix}_moderation`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModerationRecord {
    pub user_id: String,
    pub updated_at: String,
    pub display_name: String,
    pub block: bool,
    pub mute: bool,
}

/// Typed repository backed by [`Partition::LocalModeration`].
pub struct LocalModerationRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> LocalModerationRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    pub fn get(&self, owner: &str, user_id: &str) -> Result<Option<LocalModerationRecord>> {
        self.store
            .get_typed(Partition::LocalModeration, entity_key(owner, user_id))
    }

    pub fn set(&self, owner: &str, record: &LocalModerationRecord) -> Result<()> {
        self.store.put_typed(
            Partition::LocalModeration,
            entity_key(owner, &record.user_id),
            record,
        )
    }

    pub fn set_many(&self, owner: &str, records: &[LocalModerationRecord]) -> Result<()> {
        let mut batch = self.store.batch();
        for record in records {
            batch.put_typed(
                Partition::LocalModeration,
                entity_key(owner, &record.user_id),
                record,
            )?;
        }
        batch.commit()
    }

    pub fn delete(&self, owner: &str, user_id: &str) -> Result<()> {
        self.store
            .delete_bytes(Partition::LocalModeration, &entity_key(owner, user_id))
    }

    pub fn list(&self, owner: &str) -> Result<Vec<LocalModerationRecord>> {
        let rows = self.store.scan_prefix_typed::<LocalModerationRecord>(
            Partition::LocalModeration,
            entity_prefix(owner),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }
}
