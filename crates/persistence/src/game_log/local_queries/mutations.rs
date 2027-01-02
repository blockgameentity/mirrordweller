use std::collections::HashSet;

use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::repos::GameLogKind;

use crate::ownership::OwnerId;

use super::super::store_helpers::{
    canonical_owner, query_owners, records_at_ts, remove_record_in_batch, row_id_to_seq, scan_kind,
    scan_location,
};
use super::*;

pub fn game_log_entries_add(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    kind: GameLogWriteKind,
    entries: Vec<Value>,
) -> Result<u64, Error> {
    let batch = game_log_batch_for_kind(kind, entries);
    write_game_log_batch(db, owner_user_id, &batch).map(|count| count.affected())
}

pub fn game_log_instance_delete_by_location(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    location: String,
) -> Result<i64, Error> {
    let owner = canonical_owner(owner_user_id);
    let location = normalize_text(location);
    db.with_store(|store| {
        let rows = scan_location(
            store,
            &query_owners(&owner),
            &location,
            Some(GameLogKind::Location),
        )?;
        let count = rows.len() as i64;
        if count > 0 {
            let mut wb = store.batch();
            for (scope, rec) in rows {
                remove_record_in_batch(&mut wb, &scope, &rec)?;
            }
            wb.commit()?;
        }
        Ok(count)
    })
}

pub fn game_log_instance_delete(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    location: String,
    event_ids: Vec<i64>,
) -> Result<i64, Error> {
    let location = normalize_text(location);
    let target_seqs: HashSet<u64> = event_ids.into_iter().filter_map(row_id_to_seq).collect();
    if target_seqs.is_empty() {
        return Ok(0);
    }
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let rows = scan_location(
            store,
            &query_owners(&owner),
            &location,
            Some(GameLogKind::JoinLeave),
        )?;
        let mut wb = store.batch();
        let mut deleted = 0_i64;
        for (scope, rec) in rows {
            if target_seqs.contains(&rec.seq) {
                remove_record_in_batch(&mut wb, &scope, &rec)?;
                deleted += 1;
            }
        }
        if deleted > 0 {
            wb.commit()?;
        }
        Ok(deleted)
    })
}

pub fn game_log_entry_delete(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    kind: GameLogEntryDeleteKind,
    entry: Value,
) -> Result<i64, Error> {
    let row_id = value_as_i64(
        object_field(&entry, "rowId")
            .or_else(|| object_field(&entry, "id"))
            .unwrap_or(&Value::Null),
    );
    let target_kind = match kind {
        GameLogEntryDeleteKind::VideoPlay => GameLogKind::VideoPlay,
        GameLogEntryDeleteKind::Event => GameLogKind::Event,
        GameLogEntryDeleteKind::External => GameLogKind::External,
        GameLogEntryDeleteKind::StringLoad
        | GameLogEntryDeleteKind::ImageLoad
        | GameLogEntryDeleteKind::ResourceLoad => GameLogKind::ResourceLoad,
    };
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let owners = query_owners(&owner);
        let mut wb = store.batch();
        let mut deleted = 0_i64;
        if let Some(target_seq) = row_id_to_seq(row_id) {
            for (scope, rec) in scan_kind(store, &owners, target_kind, None)? {
                if rec.seq == target_seq {
                    remove_record_in_batch(&mut wb, &scope, &rec)?;
                    deleted += 1;
                }
            }
        } else {
            let created_at = object_field_string(&entry, &["created_at", "createdAt"]);
            let ts = parse_iso_to_ms(&created_at);
            for scope in owners {
                for rec in records_at_ts(store, scope, ts)? {
                    if rec.effective_kind() != target_kind || rec.created_at != created_at {
                        continue;
                    }
                    let matches = match kind {
                        GameLogEntryDeleteKind::VideoPlay => {
                            rec.video_url == object_field_string(&entry, &["videoUrl", "video_url"])
                        }
                        GameLogEntryDeleteKind::Event => {
                            rec.data == object_field_string(&entry, &["data"])
                        }
                        GameLogEntryDeleteKind::External => {
                            rec.message == object_field_string(&entry, &["message"])
                        }
                        GameLogEntryDeleteKind::StringLoad
                        | GameLogEntryDeleteKind::ImageLoad
                        | GameLogEntryDeleteKind::ResourceLoad => {
                            rec.resource_url
                                == object_field_string(&entry, &["resourceUrl", "resource_url"])
                        }
                    };
                    if matches {
                        remove_record_in_batch(&mut wb, scope, &rec)?;
                        deleted += 1;
                    }
                }
            }
        }
        if deleted > 0 {
            wb.commit()?;
        }
        Ok(deleted)
    })
}
