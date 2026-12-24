use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;
pub use vrcx_0_contracts::friend_log::{
    FriendLogCurrentEntryInput, FriendLogCurrentOutput, FriendLogDeleteOptionsInput,
    FriendLogHistoryEntryInput, FriendLogHistoryOutput, FriendLogHistoryQueryInput,
    FriendLogMutationResult, FriendLogReplaceOptionsInput, FriendLogUpsertOptionsInput,
};
use vrcx_0_contracts::realtime::{FriendLogDelete, FriendLogUpsert};
use vrcx_0_core::friend_log::{
    plan_friend_log_upsert, FriendLogCurrent, FriendLogUpsertInput, FriendLogUpsertPlan,
};
use vrcx_0_store_fjall::keys::{
    parse_iso_to_ms, tagged_entity_key, tagged_entity_prefix, tagged_ts_key, tagged_ts_prefix,
};
use vrcx_0_store_fjall::{
    FjallStore, FriendCurrentRecord, FriendLogEventRecord, FriendsRepo, Partition, WriteBatch,
};

use crate::common::{normalize_text, value_as_i64};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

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

fn history_to_output(rec: FriendLogEventRecord) -> FriendLogHistoryOutput {
    FriendLogHistoryOutput {
        row_id: rec.seq as i64,
        created_at: rec.created_at,
        r#type: rec.event_type,
        user_id: rec.user_id,
        display_name: rec.display_name,
        previous_display_name: rec.previous_display_name,
        trust_level: rec.trust_level,
        previous_trust_level: rec.previous_trust_level,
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

pub fn friend_log_history_query(
    db: &DatabaseService,
    query: FriendLogHistoryQueryInput,
) -> Result<Vec<FriendLogHistoryOutput>, Error> {
    let owner = normalize_text(query.user_id);
    if owner.is_empty() {
        return Ok(Vec::new());
    }
    normalize_user_table_prefix(&owner)?;
    let target_user_id = normalize_text(query.target_user_id);
    let types: BTreeSet<String> = query
        .types
        .into_iter()
        .map(normalize_text)
        .filter(|v| !v.is_empty())
        .collect();
    let excluded: BTreeSet<String> = query
        .excluded_types
        .into_iter()
        .map(normalize_text)
        .filter(|v| !v.is_empty())
        .collect();
    let from_ms = (!query.date_from.is_empty()).then(|| parse_iso_to_ms(&query.date_from));
    let to_ms = (!query.date_to.is_empty()).then(|| parse_iso_to_ms(&query.date_to));
    let paged = query.limit.is_some() || query.cursor.is_some();
    let cursor = query
        .cursor
        .map(|c| (parse_iso_to_ms(&c.created_at), c.row_id));

    db.with_store(|store| {
        let mut rows: Vec<FriendLogEventRecord> = store
            .scan_prefix_typed::<FriendLogEventRecord>(
                Partition::Friends,
                tagged_ts_prefix(FRIEND_TAG_HISTORY, &owner),
            )?
            .into_iter()
            .map(|(_, ev)| ev)
            .filter(|ev| {
                if ev.user_id.trim().is_empty() {
                    return false;
                }
                if !target_user_id.is_empty() && ev.user_id != target_user_id {
                    return false;
                }
                if !types.is_empty() && !types.contains(&ev.event_type) {
                    return false;
                }
                if excluded.contains(&ev.event_type) {
                    return false;
                }
                if let Some(f) = from_ms {
                    if ev.created_at_ms < f {
                        return false;
                    }
                }
                if let Some(t) = to_ms {
                    if ev.created_at_ms > t {
                        return false;
                    }
                }
                if let Some((c_ms, c_id)) = cursor {
                    let row_key = (ev.created_at_ms, ev.seq as i64);
                    if row_key >= (c_ms, c_id) {
                        return false;
                    }
                }
                true
            })
            .collect();

        if paged {
            rows.sort_by(|a, b| {
                b.created_at_ms
                    .cmp(&a.created_at_ms)
                    .then_with(|| b.seq.cmp(&a.seq))
            });
        } else {
            rows.sort_by(|a, b| {
                b.created_at
                    .cmp(&a.created_at)
                    .then_with(|| b.seq.cmp(&a.seq))
            });
        }
        if let Some(limit) = query.limit {
            rows.truncate(limit.max(1) as usize);
        }
        Ok(rows.into_iter().map(history_to_output).collect())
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

pub fn friend_log_history_add(
    db: &DatabaseService,
    user_id: String,
    entries: Vec<FriendLogHistoryEntryInput>,
) -> Result<i64, Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        let mut existing: BTreeSet<(String, String, String)> = store
            .scan_prefix_typed::<FriendLogEventRecord>(
                Partition::Friends,
                tagged_ts_prefix(FRIEND_TAG_HISTORY, &owner),
            )?
            .into_iter()
            .map(|(_, ev)| (ev.created_at, ev.event_type, ev.user_id))
            .collect();
        let mut batch = store.batch();
        let mut written_count = 0i64;
        for entry in &entries {
            let uid = normalize_text(&entry.user_id);
            if entry.r#type.trim().is_empty() || uid.is_empty() {
                continue;
            }
            let dedup_key = (entry.created_at.clone(), entry.r#type.clone(), uid);
            if !existing.insert(dedup_key) {
                continue;
            }
            add_friend_log_history_entry(store, &mut batch, &owner, entry)?;
            written_count += 1;
        }
        if written_count > 0 {
            batch.commit()?;
        }
        Ok(written_count)
    })
}

pub fn friend_log_history_delete(
    db: &DatabaseService,
    user_id: String,
    entry: FriendLogHistoryEntryInput,
) -> Result<i64, Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let row_id = value_as_i64(&entry.row_id);
    let uid = normalize_text(entry.user_id);

    db.with_store(|store| {
        let rows = store.scan_prefix_typed::<FriendLogEventRecord>(
            Partition::Friends,
            tagged_ts_prefix(FRIEND_TAG_HISTORY, &owner),
        )?;
        let mut batch = store.batch();
        let mut deleted = 0i64;
        for (k, ev) in rows {
            let matches = if row_id > 0 {
                ev.seq as i64 == row_id
            } else {
                ev.created_at == entry.created_at && ev.event_type == entry.r#type && ev.user_id == uid
            };
            if matches {
                batch.delete(Partition::Friends, k)?;
                deleted += 1;
            }
        }
        if deleted > 0 {
            batch.commit()?;
        }
        Ok(deleted)
    })
}

pub(crate) fn add_friend_log_history_entry(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &FriendLogHistoryEntryInput,
) -> Result<(), Error> {
    let user_id = normalize_text(&entry.user_id);
    if entry.r#type.trim().is_empty() || user_id.is_empty() {
        return Ok(());
    }
    let created_at_ms = parse_iso_to_ms(&entry.created_at);
    let seq = store.next_live_seq()?;
    let ev = FriendLogEventRecord {
        seq,
        created_at: entry.created_at.clone(),
        created_at_ms,
        event_type: entry.r#type.clone(),
        user_id,
        display_name: entry.display_name.clone(),
        previous_display_name: entry.previous_display_name.clone(),
        trust_level: entry.trust_level.clone(),
        previous_trust_level: entry.previous_trust_level.clone(),
        friend_number: value_as_i64(&entry.friend_number),
    };
    let key = tagged_ts_key(FRIEND_TAG_HISTORY, owner, created_at_ms, seq);
    batch.put_typed(Partition::Friends, key, &ev)?;
    Ok(())
}

pub(crate) fn current_friend_trust_level(entry: &FriendLogCurrentEntryInput) -> String {
    entry
        .trust_level
        .clone()
        .unwrap_or_else(|| "Visitor".to_string())
}

struct FriendLogHistoryEntry<'a> {
    created_at: &'a str,
    entry_type: &'a str,
    user_id: &'a str,
    display_name: &'a str,
    previous_display_name: &'a str,
    trust_level: &'a str,
    previous_trust_level: &'a str,
    friend_number: i64,
}

pub(crate) struct WrittenFriendLogCurrent {
    pub(crate) plan: FriendLogUpsertPlan,
    pub(crate) inserted: bool,
    pub(crate) affected: u64,
}

pub(crate) fn write_friend_log_current(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: FriendLogUpsertInput<'_>,
) -> Result<Option<WrittenFriendLogCurrent>, Error> {
    let target_user_id = normalize_text(entry.target_user_id);
    if target_user_id.is_empty() {
        return Ok(None);
    }
    let existing = FriendsRepo::new(store).get_current(owner, &target_user_id)?;
    let Some(plan) = plan_friend_log_upsert(
        entry,
        existing.as_ref().map(|existing| FriendLogCurrent {
            display_name: &existing.display_name,
            trust_level: &existing.trust_level,
            friend_number: existing.friend_number,
        }),
        || next_friend_number(store, owner),
    )?
    else {
        return Ok(None);
    };
    let inserted = existing.is_none();
    let friend_number = if inserted || plan.friend_number > 0 {
        plan.friend_number
    } else {
        existing.as_ref().map(|e| e.friend_number).unwrap_or(0)
    };
    let rec = FriendCurrentRecord {
        user_id: plan.user_id.clone(),
        display_name: plan.display_name.clone(),
        trust_level: plan.trust_level.clone(),
        friend_number,
    };
    batch.put_typed(
        Partition::Friends,
        tagged_entity_key(FRIEND_TAG_CURRENT, owner, &plan.user_id),
        &rec,
    )?;
    Ok(Some(WrittenFriendLogCurrent {
        plan,
        inserted,
        affected: 1,
    }))
}

pub(crate) fn upsert_friend_log_current(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &FriendLogUpsert,
) -> Result<u64, Error> {
    let Some(WrittenFriendLogCurrent {
        plan, mut affected, ..
    }) = write_friend_log_current(
        store,
        batch,
        owner,
        FriendLogUpsertInput {
            target_user_id: &entry.target_user_id,
            display_name: &entry.display_name,
            trust_level: &entry.trust_level,
            friend_number: entry.friend_number,
            force_history: entry.force_history,
        },
    )?
    else {
        return Ok(0);
    };
    for history in &plan.history {
        affected = affected.saturating_add(add_friend_log_history(
            store,
            batch,
            owner,
            &FriendLogHistoryEntry {
                created_at: &entry.created_at,
                entry_type: history.entry_type,
                user_id: &plan.user_id,
                display_name: &plan.display_name,
                previous_display_name: &history.previous_display_name,
                trust_level: &plan.trust_level,
                previous_trust_level: &history.previous_trust_level,
                friend_number: plan.friend_number,
            },
        )?);
    }
    Ok(affected)
}

pub(crate) fn delete_friend_log_current(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &FriendLogDelete,
) -> Result<u64, Error> {
    let target_user_id = normalize_text(&entry.target_user_id);
    if target_user_id.is_empty() {
        return Ok(0);
    }
    let Some(existing) = FriendsRepo::new(store).get_current(owner, &target_user_id)? else {
        return Ok(0);
    };
    batch.delete(
        Partition::Friends,
        tagged_entity_key(FRIEND_TAG_CURRENT, owner, &target_user_id),
    )?;
    let mut affected = 1u64;
    affected = affected.saturating_add(add_friend_log_history(
        store,
        batch,
        owner,
        &FriendLogHistoryEntry {
            created_at: &entry.created_at,
            entry_type: "Unfriend",
            user_id: &existing.user_id,
            display_name: &existing.display_name,
            previous_display_name: "",
            trust_level: &existing.trust_level,
            previous_trust_level: "",
            friend_number: existing.friend_number,
        },
    )?);
    Ok(affected)
}

fn add_friend_log_history(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &FriendLogHistoryEntry<'_>,
) -> Result<u64, Error> {
    let created_at_ms = parse_iso_to_ms(entry.created_at);
    let seq = store.next_live_seq()?;
    let ev = FriendLogEventRecord {
        seq,
        created_at: entry.created_at.to_owned(),
        created_at_ms,
        event_type: entry.entry_type.to_owned(),
        user_id: entry.user_id.to_owned(),
        display_name: entry.display_name.to_owned(),
        previous_display_name: entry.previous_display_name.to_owned(),
        trust_level: entry.trust_level.to_owned(),
        previous_trust_level: entry.previous_trust_level.to_owned(),
        friend_number: entry.friend_number,
    };
    let key = tagged_ts_key(FRIEND_TAG_HISTORY, owner, created_at_ms, seq);
    batch.put_typed(Partition::Friends, key, &ev)?;
    Ok(1)
}

fn next_friend_number(store: &FjallStore, owner: &str) -> Result<i64, Error> {
    let current = FriendsRepo::new(store).list_current(owner)?;
    let count = current.len() as i64;
    let max_current = current.iter().map(|r| r.friend_number).max().unwrap_or(0);
    let max_history = store
        .scan_prefix_typed::<FriendLogEventRecord>(
            Partition::Friends,
            tagged_ts_prefix(FRIEND_TAG_HISTORY, owner),
        )?
        .into_iter()
        .map(|(_, ev)| ev.friend_number)
        .max()
        .unwrap_or(0);
    let max_number = max_current.max(max_history);
    Ok(if max_number > 0 {
        max_number + 1
    } else {
        count + 1
    })
}

#[cfg(test)]
mod friends_tests;
