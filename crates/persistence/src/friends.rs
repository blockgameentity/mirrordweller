mod history;
mod write;

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
pub use vrcx_0_contracts::friend_log::{
    FriendLogCurrentEntryInput, FriendLogCurrentOutput, FriendLogDeleteOptionsInput,
    FriendLogHistoryEntryInput, FriendLogHistoryOutput, FriendLogHistoryQueryInput,
    FriendLogMutationResult, FriendLogReplaceOptionsInput, FriendLogUpsertOptionsInput,
};
use vrcx_0_core::friend_log::FriendLogUpsertInput;
use vrcx_0_store_fjall::keys::{tagged_entity_key, tagged_entity_prefix};
use vrcx_0_store_fjall::{FriendCurrentRecord, FriendsRepo, Partition};

use crate::common::{normalize_text, value_as_i64};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

pub use history::{friend_log_history_add, friend_log_history_delete, friend_log_history_query};
use write::{add_friend_log_history_entry, current_friend_trust_level, write_friend_log_current};
pub(crate) use write::{delete_friend_log_current, upsert_friend_log_current};

const FRIEND_TAG_CURRENT: u8 = b'c';
const FRIEND_TAG_HISTORY: u8 = b'h';

fn current_to_output(rec: FriendCurrentRecord) -> FriendLogCurrentOutput {
    FriendLogCurrentOutput {
        user_id: rec.user_id,
        display_name: rec.display_name,
        trust_level: rec.trust_level,
        friend_number: rec.friend_number,
    }
}

pub fn friend_log_current_list(
    db: &DatabaseService,
    user_id: String,
) -> Result<Vec<FriendLogCurrentOutput>, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(Vec::new());
    }
    normalize_user_table_prefix(&user_id)?;
    db.with_store(|store| {
        let mut list: Vec<FriendLogCurrentOutput> = FriendsRepo::new(store)
            .list_current(&user_id)?
            .into_iter()
            .filter(|row| !row.user_id.trim().is_empty())
            .map(current_to_output)
            .collect();
        list.sort_by(|a, b| {
            a.friend_number
                .cmp(&b.friend_number)
                .then_with(|| {
                    a.display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase())
                })
                .then_with(|| a.user_id.cmp(&b.user_id))
        });
        Ok(list)
    })
}

/// Current display names for a specific set of friend user ids.
pub fn friend_display_names(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    user_ids: &[String],
) -> Result<HashMap<String, String>, Error> {
    let owner = normalize_text(owner_user_id.as_str());
    if owner.is_empty() || user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        let repo = FriendsRepo::new(store);
        let mut names = HashMap::new();
        for user_id in user_ids {
            if let Some(rec) = repo.get_current(&owner, user_id)? {
                if !rec.user_id.is_empty() {
                    names.insert(rec.user_id, rec.display_name);
                }
            }
        }
        Ok(names)
    })
}

pub fn friend_log_replace_current(
    db: &DatabaseService,
    user_id: String,
    entries: Vec<FriendLogCurrentEntryInput>,
    options: FriendLogReplaceOptionsInput,
) -> Result<FriendLogMutationResult, Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;

    db.with_store(|store| {
        let mut current: BTreeMap<String, FriendCurrentRecord> = FriendsRepo::new(store)
            .list_current(&owner)?
            .into_iter()
            .map(|r| (r.user_id.clone(), r))
            .collect();
        let mut batch = store.batch();
        let mut written_history_count = 0i64;

        for entry in &options.history_entries {
            let target_user_id = normalize_text(&entry.user_id);
            if target_user_id.is_empty() {
                continue;
            }
            if current.remove(&target_user_id).is_some() {
                add_friend_log_history_entry(store, &mut batch, &owner, entry)?;
                written_history_count += 1;
            }
        }
        for entry in &options.added_history_entries {
            let target_user_id = normalize_text(&entry.user_id);
            if target_user_id.is_empty() {
                continue;
            }
            if !current.contains_key(&target_user_id) {
                add_friend_log_history_entry(store, &mut batch, &owner, entry)?;
                written_history_count += 1;
            }
        }

        for (k, _) in store.scan_prefix_raw(
            Partition::Friends,
            tagged_entity_prefix(FRIEND_TAG_CURRENT, &owner),
        )? {
            batch.delete(Partition::Friends, k)?;
        }
        for entry in &entries {
            let target_user_id = normalize_text(&entry.user_id);
            if target_user_id.is_empty() {
                continue;
            }
            let rec = FriendCurrentRecord {
                user_id: target_user_id.clone(),
                display_name: entry.display_name.clone(),
                trust_level: current_friend_trust_level(entry),
                friend_number: value_as_i64(&entry.friend_number),
            };
            batch.put_typed(
                Partition::Friends,
                tagged_entity_key(FRIEND_TAG_CURRENT, &owner, &target_user_id),
                &rec,
            )?;
        }
        batch.commit()?;
        Ok(FriendLogMutationResult {
            user_id: owner,
            target_user_id: String::new(),
            count: entries.len() as i64,
            inserted: None,
            history_count: written_history_count,
        })
    })
}

pub fn friend_log_delete_current_array(
    db: &DatabaseService,
    user_id: String,
    target_user_ids: Vec<String>,
    options: FriendLogDeleteOptionsInput,
) -> Result<FriendLogMutationResult, Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let normalized_ids: Vec<String> = target_user_ids
        .into_iter()
        .map(normalize_text)
        .filter(|value| !value.is_empty())
        .collect();
    if normalized_ids.is_empty() {
        return Ok(FriendLogMutationResult {
            user_id: owner,
            target_user_id: String::new(),
            count: 0,
            inserted: None,
            history_count: 0,
        });
    }
    db.with_store(|store| {
        let repo = FriendsRepo::new(store);
        let mut batch = store.batch();
        let mut deleted_count = 0i64;
        let mut written_history_count = 0i64;
        for target_user_id in &normalized_ids {
            if repo.get_current(&owner, target_user_id)?.is_some() {
                batch.delete(
                    Partition::Friends,
                    tagged_entity_key(FRIEND_TAG_CURRENT, &owner, target_user_id),
                )?;
                deleted_count += 1;
                if let Some(entry) = options
                    .history_entries
                    .iter()
                    .find(|entry| normalize_text(&entry.user_id) == *target_user_id)
                {
                    add_friend_log_history_entry(store, &mut batch, &owner, entry)?;
                    written_history_count += 1;
                }
            }
        }
        batch.commit()?;
        Ok(FriendLogMutationResult {
            user_id: owner,
            target_user_id: String::new(),
            count: deleted_count,
            inserted: None,
            history_count: written_history_count,
        })
    })
}

pub fn friend_log_upsert_current(
    db: &DatabaseService,
    user_id: String,
    entry: FriendLogCurrentEntryInput,
    options: FriendLogUpsertOptionsInput,
) -> Result<FriendLogMutationResult, Error> {
    let owner = normalize_text(&user_id);
    let target_user_id = normalize_text(&entry.user_id);
    if target_user_id.is_empty() {
        return Ok(FriendLogMutationResult {
            user_id: owner,
            target_user_id: String::new(),
            count: 0,
            inserted: Some(false),
            history_count: 0,
        });
    }
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        let mut batch = store.batch();
        let Some(written) = write_friend_log_current(
            store,
            &mut batch,
            &owner,
            FriendLogUpsertInput {
                target_user_id: &target_user_id,
                display_name: &entry.display_name,
                trust_level: entry.trust_level.as_deref().unwrap_or_default(),
                friend_number: value_as_i64(&entry.friend_number),
                force_history: options.force_history,
            },
            &mut 0,
        )?
        else {
            return Ok(FriendLogMutationResult {
                user_id: owner,
                target_user_id,
                count: 1,
                inserted: Some(false),
                history_count: 0,
            });
        };
        let mut history_count = 0i64;
        if let Some(history_entry) = options
            .history_entry
            .as_ref()
            .filter(|_| written.inserted || options.force_history)
        {
            let mut history_entry = history_entry.clone();
            history_entry.user_id = target_user_id.clone();
            if history_entry.trust_level.trim().is_empty() {
                history_entry.trust_level = written.plan.trust_level.clone();
            }
            if value_as_i64(&history_entry.friend_number) <= 0 {
                history_entry.friend_number = Value::from(written.plan.friend_number);
            }
            add_friend_log_history_entry(store, &mut batch, &owner, &history_entry)?;
            history_count = 1;
        }
        batch.commit()?;
        Ok(FriendLogMutationResult {
            user_id: owner,
            target_user_id,
            count: 1,
            inserted: Some(written.inserted),
            history_count,
        })
    })
}

#[cfg(test)]
mod friends_tests;
