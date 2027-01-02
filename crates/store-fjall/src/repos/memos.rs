//! Memos (user, world, avatar) and per-owner user notes repository.

use serde::{Deserialize, Serialize};

use crate::keys::{tagged_entity_key, tagged_entity_prefix};
use crate::partition::Partition;
use crate::store::{FjallStore, Result};

const TAG_USER_MEMO: u8 = b'u';
const TAG_WORLD_MEMO: u8 = b'w';
const TAG_AVATAR_MEMO: u8 = b'a';
const TAG_USER_NOTE: u8 = b'n';

/// Generic memo record for a user, world, or avatar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoRecord {
    pub id: String,
    pub edited_at: String,
    pub memo: String,
}

/// Per-owner friend note record (`{user_prefix}_notes`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserNoteRecord {
    pub user_id: String,
    pub display_name: String,
    pub note: String,
    pub created_at: String,
}

/// Typed repository backed by [`Partition::Memos`].
pub struct MemosRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> MemosRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    // --- User memos (global) ---

    pub fn get_user_memo(&self, user_id: &str) -> Result<Option<MemoRecord>> {
        self.store.get_typed(
            Partition::Memos,
            tagged_entity_key(TAG_USER_MEMO, "", user_id),
        )
    }

    pub fn save_user_memo(&self, record: &MemoRecord) -> Result<()> {
        let key = tagged_entity_key(TAG_USER_MEMO, "", &record.id);
        if record.memo.is_empty() {
            return self.store.delete_bytes(Partition::Memos, &key);
        }
        self.store.put_typed(Partition::Memos, key, record)
    }

    pub fn delete_user_memo(&self, user_id: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::Memos,
            &tagged_entity_key(TAG_USER_MEMO, "", user_id),
        )
    }

    pub fn list_user_memos(&self) -> Result<Vec<MemoRecord>> {
        let rows = self.store.scan_prefix_typed::<MemoRecord>(
            Partition::Memos,
            tagged_entity_prefix(TAG_USER_MEMO, ""),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    pub fn count_user_memos(&self) -> Result<usize> {
        self.store
            .count_prefix(Partition::Memos, tagged_entity_prefix(TAG_USER_MEMO, ""))
    }

    pub fn list_user_memos_page(&self, offset: usize, limit: usize) -> Result<Vec<MemoRecord>> {
        let mut all = self.list_user_memos()?;
        all.sort_by(|a, b| b.edited_at.cmp(&a.edited_at).then_with(|| a.id.cmp(&b.id)));
        Ok(all.into_iter().skip(offset).take(limit).collect())
    }

    // --- World memos (global) ---

    pub fn get_world_memo(&self, world_id: &str) -> Result<Option<MemoRecord>> {
        self.store.get_typed(
            Partition::Memos,
            tagged_entity_key(TAG_WORLD_MEMO, "", world_id),
        )
    }

    pub fn save_world_memo(&self, record: &MemoRecord) -> Result<()> {
        let key = tagged_entity_key(TAG_WORLD_MEMO, "", &record.id);
        if record.memo.is_empty() {
            return self.store.delete_bytes(Partition::Memos, &key);
        }
        self.store.put_typed(Partition::Memos, key, record)
    }

    pub fn list_world_memos(&self) -> Result<Vec<MemoRecord>> {
        let rows = self.store.scan_prefix_typed::<MemoRecord>(
            Partition::Memos,
            tagged_entity_prefix(TAG_WORLD_MEMO, ""),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    // --- Avatar memos (global) ---

    pub fn get_avatar_memo(&self, avatar_id: &str) -> Result<Option<MemoRecord>> {
        self.store.get_typed(
            Partition::Memos,
            tagged_entity_key(TAG_AVATAR_MEMO, "", avatar_id),
        )
    }

    pub fn save_avatar_memo(&self, record: &MemoRecord) -> Result<()> {
        let key = tagged_entity_key(TAG_AVATAR_MEMO, "", &record.id);
        if record.memo.is_empty() {
            return self.store.delete_bytes(Partition::Memos, &key);
        }
        self.store.put_typed(Partition::Memos, key, record)
    }

    pub fn list_avatar_memos(&self) -> Result<Vec<MemoRecord>> {
        let rows = self.store.scan_prefix_typed::<MemoRecord>(
            Partition::Memos,
            tagged_entity_prefix(TAG_AVATAR_MEMO, ""),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    // --- Per-owner user notes ---

    pub fn get_user_note(&self, owner: &str, user_id: &str) -> Result<Option<UserNoteRecord>> {
        self.store.get_typed(
            Partition::Memos,
            tagged_entity_key(TAG_USER_NOTE, owner, user_id),
        )
    }

    pub fn save_user_note(&self, owner: &str, record: &UserNoteRecord) -> Result<()> {
        let key = tagged_entity_key(TAG_USER_NOTE, owner, &record.user_id);
        if record.note.is_empty() {
            return self.store.delete_bytes(Partition::Memos, &key);
        }
        self.store.put_typed(Partition::Memos, key, record)
    }

    pub fn delete_user_note(&self, owner: &str, user_id: &str) -> Result<()> {
        self.store.delete_bytes(
            Partition::Memos,
            &tagged_entity_key(TAG_USER_NOTE, owner, user_id),
        )
    }

    pub fn list_user_notes(&self, owner: &str) -> Result<Vec<UserNoteRecord>> {
        let rows = self.store.scan_prefix_typed::<UserNoteRecord>(
            Partition::Memos,
            tagged_entity_prefix(TAG_USER_NOTE, owner),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }
}
