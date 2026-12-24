use std::collections::{HashMap, HashSet};

use chrono::{DateTime, FixedOffset};
pub use vrcx_0_contracts::local_moderation::{
    LocalModerationInput, LocalModerationOutput, RemoteModerationInput,
};
use vrcx_0_store_fjall::keys::entity_key;
use vrcx_0_store_fjall::repos::{LocalModerationRecord, LocalModerationRepo};
use vrcx_0_store_fjall::Partition;

use crate::common::{normalize_text, now_iso};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ModerationMetadataCandidate {
    created_at: DateTime<FixedOffset>,
    created: String,
    display_name: String,
    kind: String,
}

fn to_output(record: LocalModerationRecord) -> LocalModerationOutput {
    LocalModerationOutput {
        user_id: record.user_id,
        updated_at: record.updated_at,
        display_name: record.display_name,
        block: record.block,
        mute: record.mute,
    }
}

pub fn local_moderation_list(
    db: &DatabaseService,
    owner_user_id: OwnerId,
) -> Result<Vec<LocalModerationOutput>, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    if owner_user_id.is_empty() {
        return Ok(Vec::new());
    }
    normalize_user_table_prefix(&owner_user_id)?;
    let owner = &owner_user_id;
    db.with_store(|store| {
        Ok(LocalModerationRepo::new(store)
            .list(&owner)?
            .into_iter()
            .map(to_output)
            .collect())
    })
}

pub fn local_moderation_get(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    user_id: String,
) -> Result<Option<LocalModerationOutput>, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    let user_id = normalize_text(user_id);
    if owner_user_id.is_empty() || user_id.is_empty() {
        return Ok(None);
    }
    normalize_user_table_prefix(&owner_user_id)?;
    let owner = &owner_user_id;
    db.with_store(|store| {
        Ok(LocalModerationRepo::new(store)
            .get(&owner, &user_id)?
            .map(to_output))
    })
}

pub fn local_moderation_set(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    entry: LocalModerationInput,
) -> Result<(), Error> {
    set_local_moderation_row(db, &owner_user_id, &entry)
}

pub fn local_moderation_delete(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    user_id: String,
) -> Result<(), Error> {
    delete_local_moderation_row(db, &owner_user_id, &user_id)
}

pub fn local_moderation_sync_snapshot(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    rows: Vec<RemoteModerationInput>,
) -> Result<Vec<LocalModerationOutput>, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    if owner_user_id.is_empty() {
        return Ok(Vec::new());
    }
    normalize_user_table_prefix(&owner_user_id)?;
    let owner = &owner_user_id;

    let mut moderation_by_user_id: HashMap<String, LocalModerationOutput> = HashMap::new();
    let mut metadata_by_user_id: HashMap<String, ModerationMetadataCandidate> = HashMap::new();
    for row in rows {
        if row.r#type != "block" && row.r#type != "mute" {
            continue;
        }
        let target_user_id = normalize_text(row.target_user_id);
        if target_user_id.is_empty() {
            continue;
        }
        let entry = moderation_by_user_id
            .entry(target_user_id.clone())
            .or_insert_with(|| LocalModerationOutput {
                user_id: target_user_id.clone(),
                updated_at: String::new(),
                display_name: String::new(),
                block: false,
                mute: false,
            });
        if let Ok(created_at) = DateTime::parse_from_rfc3339(row.created.trim()) {
            let candidate = ModerationMetadataCandidate {
                created_at,
                created: row.created.clone(),
                display_name: row.target_display_name.clone(),
                kind: row.r#type.clone(),
            };
            if metadata_by_user_id
                .get(&target_user_id)
                .is_none_or(|current| candidate > *current)
            {
                entry.updated_at = candidate.created.clone();
                entry.display_name = candidate.display_name.clone();
                metadata_by_user_id.insert(target_user_id.clone(), candidate);
            }
        } else if !metadata_by_user_id.contains_key(&target_user_id)
            && !row.target_display_name.trim().is_empty()
            && row.target_display_name > entry.display_name
        {
            entry.display_name = row.target_display_name.clone();
        }
        if row.r#type == "block" {
            entry.block = true;
        }
        if row.r#type == "mute" {
            entry.mute = true;
        }
    }
    for entry in moderation_by_user_id.values_mut() {
        if entry.updated_at.is_empty() {
            entry.updated_at = now_iso();
        }
    }

    let target_ids: HashSet<String> = moderation_by_user_id.keys().cloned().collect();
    db.with_store(|store| {
        let existing = LocalModerationRepo::new(store).list(&owner)?;
        let mut batch = store.batch();
        for old in existing {
            if !target_ids.contains(&old.user_id) {
                batch.delete(
                    Partition::LocalModeration,
                    entity_key(&owner, &old.user_id),
                )?;
            }
        }
        for entry in moderation_by_user_id.values() {
            let rec = LocalModerationRecord {
                user_id: entry.user_id.clone(),
                updated_at: entry.updated_at.clone(),
                display_name: entry.display_name.clone(),
                block: entry.block,
                mute: entry.mute,
            };
            batch.put_typed(
                Partition::LocalModeration,
                entity_key(&owner, &entry.user_id),
                &rec,
            )?;
        }
        batch.commit()?;
        Ok(())
    })?;

    Ok(moderation_by_user_id.into_values().collect())
}

pub(crate) fn set_local_moderation_row(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    entry: &LocalModerationInput,
) -> Result<(), Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    let user_id = normalize_text(&entry.user_id);
    if owner_user_id.is_empty() || user_id.is_empty() {
        return Ok(());
    }
    normalize_user_table_prefix(&owner_user_id)?;
    let owner = &owner_user_id;
    let rec = LocalModerationRecord {
        user_id,
        updated_at: entry.updated_at.clone(),
        display_name: entry.display_name.clone(),
        block: entry.block,
        mute: entry.mute,
    };
    db.with_store(|store| {
        LocalModerationRepo::new(store).set(&owner, &rec)?;
        Ok(())
    })
}

pub(crate) fn delete_local_moderation_row(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
) -> Result<(), Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    let user_id = normalize_text(user_id);
    if owner_user_id.is_empty() || user_id.is_empty() {
        return Ok(());
    }
    normalize_user_table_prefix(&owner_user_id)?;
    let owner = &owner_user_id;
    db.with_store(|store| {
        LocalModerationRepo::new(store).delete(&owner, &user_id)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests;
