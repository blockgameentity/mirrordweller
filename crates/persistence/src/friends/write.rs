//! Putting friend log entries into a write batch: the current friends and their history.

use vrcx_0_contracts::friend_log::{FriendLogCurrentEntryInput, FriendLogHistoryEntryInput};
use vrcx_0_contracts::realtime::{FriendLogDelete, FriendLogUpsert};
use vrcx_0_core::friend_log::{
    plan_friend_log_upsert, FriendLogCurrent, FriendLogUpsertInput, FriendLogUpsertPlan,
};
use vrcx_0_store_fjall::keys::{
    parse_iso_to_ms, tagged_entity_key, tagged_ts_key, tagged_ts_prefix,
};
use vrcx_0_store_fjall::{
    FjallStore, FriendCurrentRecord, FriendLogEventRecord, FriendsRepo, Partition, WriteBatch,
};

use super::{FRIEND_TAG_CURRENT, FRIEND_TAG_HISTORY};
use crate::common::{normalize_text, value_as_i64};
use crate::Error;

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
    newest_number: &mut i64,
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
        || {
            // Friends added earlier in this batch are not in the store yet.
            let number = next_friend_number(store, owner)?.max(*newest_number + 1);
            *newest_number = number;
            Ok::<_, Error>(number)
        },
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
    newest_number: &mut i64,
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
        newest_number,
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
