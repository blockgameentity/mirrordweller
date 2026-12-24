//! Fills empty `location` on timed leave rows with the `Location` instance the stay started in.

use vrcx_0_store_fjall::keys::world_id_from_location;
use vrcx_0_store_fjall::{GameLogKind, GameLogRecord, GameLogRepo};

use crate::activity::{activity_iso_from_ms, parse_activity_time_ms};
use crate::game_log::ensure_game_log_tables;
use crate::game_log::store_helpers::{
    query_owners, remove_record_in_batch, scan_all_primary_owners, scan_kind,
};
use crate::Error;

use super::super::DatabaseService;

const REPAIR_CHUNK_SIZE: usize = 5000;

pub(super) fn repair_empty_leave_locations(db: &DatabaseService) -> Result<(), Error> {
    ensure_game_log_tables(db)?;
    db.with_store(|store| {
        let owners = scan_all_primary_owners(store)?;
        let owner_refs: Vec<&str> = owners.iter().map(String::as_str).collect();
        let all_locations = scan_kind(store, &owner_refs, GameLogKind::Location, None)?;
        let all_join_leave = scan_kind(store, &owner_refs, GameLogKind::JoinLeave, None)?;

        let empty_leaves: Vec<(String, GameLogRecord)> = all_join_leave
            .iter()
            .filter(|(_, rec)| {
                rec.event_type == "OnPlayerLeft" && rec.location.is_empty() && rec.time_ms > 0
            })
            .cloned()
            .collect();

        let repo = GameLogRepo::new(store);
        for chunk in empty_leaves.chunks(REPAIR_CHUNK_SIZE) {
            let mut batch = store.batch();
            let mut changed = false;
            for (owner, leave) in chunk {
                let left_at = &leave.created_at;
                let Some(left_ms) = parse_activity_time_ms(left_at)
                    .filter(|&left_ms| activity_iso_from_ms(left_ms) == *left_at)
                else {
                    continue;
                };
                let joined_ms = left_ms - leave.time_ms;
                let joined_at = activity_iso_from_ms(joined_ms);
                let allowed_owners = query_owners(owner);
                let in_scope = |candidate_owner: &str| {
                    allowed_owners
                        .iter()
                        .any(|o| vrcx_0_store_fjall::keys::normalize_owner(o) == candidate_owner)
                };

                let Some((_, started)) = all_locations
                    .iter()
                    .filter(|(loc_owner, loc)| {
                        in_scope(loc_owner) && loc.created_at <= joined_at
                    })
                    .max_by(|a, b| {
                        a.1.created_at
                            .cmp(&b.1.created_at)
                            .then_with(|| a.1.seq.cmp(&b.1.seq))
                    })
                else {
                    continue;
                };
                if !started.location.starts_with("wrld_") {
                    continue;
                }
                let has_later_location = all_locations.iter().any(|(loc_owner, loc)| {
                    in_scope(loc_owner)
                        && loc.created_at > started.created_at
                        && loc.created_at < *left_at
                });
                if has_later_location {
                    continue;
                }
                let has_conflicting_join = all_join_leave.iter().any(|(_, joined)| {
                    joined.event_type == "OnPlayerJoined"
                        && joined.created_at == joined_at
                        && ((!leave.user_id.is_empty() && joined.user_id == leave.user_id)
                            || (leave.user_id.is_empty()
                                && joined.display_name == leave.display_name))
                        && !joined.location.is_empty()
                        && joined.location != started.location
                });
                if has_conflicting_join {
                    continue;
                }
                if started.time_ms > 0
                    && parse_activity_time_ms(&started.created_at)
                        .is_none_or(|started_ms| started_ms + started.time_ms < joined_ms)
                {
                    continue;
                }

                let mut updated = leave.clone();
                updated.location = started.location.clone();
                updated.world_id = world_id_from_location(&started.location).to_owned();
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
