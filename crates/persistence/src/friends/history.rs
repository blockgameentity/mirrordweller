//! What happened to the user's friends: reading the history, adding to it and
//! deleting from it.

use std::collections::BTreeSet;

use vrcx_0_store_fjall::keys::{parse_iso_to_ms, tagged_ts_prefix};
use vrcx_0_store_fjall::{FriendLogEventRecord, Partition};

use super::write::add_friend_log_history_entry;
use super::{
    FriendLogHistoryEntryInput, FriendLogHistoryOutput, FriendLogHistoryQueryInput,
    FRIEND_TAG_HISTORY,
};
use crate::common::{normalize_text, value_as_i64};
use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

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
                ev.created_at == entry.created_at
                    && ev.event_type == entry.r#type
                    && ev.user_id == uid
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
