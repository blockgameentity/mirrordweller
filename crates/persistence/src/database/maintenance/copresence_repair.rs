use chrono::DateTime;
use vrcx_0_store_fjall::{GameLogKind, GameLogRecord, GameLogRepo};

use crate::game_log::ensure_game_log_tables;
use crate::game_log::store_helpers::{remove_record_in_batch, scan_all_primary_owners, scan_kind};
use crate::Error;

use super::super::DatabaseService;

const MAX_COPRESENCE_DURATION_MS: i64 = 24 * 60 * 60 * 1000;
const REPAIR_CHUNK_SIZE: usize = 5000;

pub(super) fn repair_zero_copresence_durations(db: &DatabaseService) -> Result<(), Error> {
    ensure_game_log_tables(db)?;
    db.with_store(|store| {
        let owners = scan_all_primary_owners(store)?;
        let owner_refs: Vec<&str> = owners.iter().map(String::as_str).collect();
        let all_rows = scan_kind(store, &owner_refs, GameLogKind::JoinLeave, None)?;

        let mut joins: Vec<&GameLogRecord> = all_rows
            .iter()
            .filter(|(_, rec)| rec.event_type == "OnPlayerJoined")
            .map(|(_, rec)| rec)
            .collect();
        joins.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.seq.cmp(&a.seq))
        });

        let zero_leaves: Vec<(String, GameLogRecord)> = all_rows
            .iter()
            .filter(|(_, rec)| {
                rec.event_type == "OnPlayerLeft"
                    && rec.time_ms == 0
                    && rec.location.starts_with("wrld_")
            })
            .cloned()
            .collect();

        let repo = GameLogRepo::new(store);
        for chunk in zero_leaves.chunks(REPAIR_CHUNK_SIZE) {
            let mut batch = store.batch();
            let mut changed = false;
            for (owner, leave) in chunk {
                let Some(join) = joins.iter().find(|join| {
                    join.location == leave.location
                        && join.created_at <= leave.created_at
                        && ((!leave.user_id.is_empty() && join.user_id == leave.user_id)
                            || (leave.user_id.is_empty()
                                && join.display_name == leave.display_name))
                }) else {
                    continue;
                };
                let (Some(join_ms), Some(leave_ms)) =
                    (rfc3339_ms(&join.created_at), rfc3339_ms(&leave.created_at))
                else {
                    continue;
                };
                let duration = leave_ms - join_ms;
                if duration <= 0 || duration > MAX_COPRESENCE_DURATION_MS {
                    continue;
                }
                let mut updated = leave.clone();
                updated.time_ms = duration;
                remove_record_in_batch(&mut batch, owner, leave)?;
                repo.write_to_batch(&mut batch, owner, &updated)?;
                changed = true;
            }
            if changed {
                batch.commit()?;
            }
        }
        Ok(())
    })
}

fn rfc3339_ms(value: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|dt| dt.timestamp_millis())
}
