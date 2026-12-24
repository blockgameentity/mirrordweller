use std::collections::HashMap;

use vrcx_0_store_fjall::repos::GameLogKind;

use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

use super::store_helpers::{
    canonical_owner, query_owners, record_sort_id_asc, record_sort_id_desc, scan_location,
    scan_user, seq_to_row_id,
};
use super::PreviousInstanceEventRow;

pub fn previous_instance_event_rows_query(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
    date_from: &str,
    date_to: &str,
    limit: usize,
) -> Result<Vec<PreviousInstanceEventRow>, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(Vec::new());
    }
    let date_from = normalize_text(date_from);
    let date_to = normalize_text(date_to);
    let owner = canonical_owner(owner_user_id);

    db.with_store(|store| {
        let owners = query_owners(&owner);
        let mut events: Vec<_> = scan_user(store, &owners, &user_id, Some(GameLogKind::JoinLeave))?
            .into_iter()
            .map(|(_, r)| r)
            .filter(|r| {
                (date_from.is_empty() || r.created_at >= date_from)
                    && (date_to.is_empty() || r.created_at <= date_to)
            })
            .collect();
        events.sort_by(record_sort_id_asc);

        let mut loc_meta_cache = HashMap::<String, Option<(String, String)>>::new();
        let mut scoped = Vec::new();
        for ev in events {
            let meta = match loc_meta_cache.get(&ev.location) {
                Some(m) => m.clone(),
                None => {
                    let mut loc_rows: Vec<_> =
                        scan_location(store, &owners, &ev.location, Some(GameLogKind::Location))?
                            .into_iter()
                            .map(|(_, r)| r)
                            .collect();
                    loc_rows.sort_by(record_sort_id_desc);
                    let found = loc_rows
                        .into_iter()
                        .next()
                        .map(|r| (r.world_name, r.group_name));
                    loc_meta_cache.insert(ev.location.clone(), found.clone());
                    found
                }
            };
            let Some((world_name, group_name)) = meta else {
                continue;
            };
            let created_at_ts = (ev.created_at_ms / 1000 * 1000) as i64;
            scoped.push(PreviousInstanceEventRow {
                created_at: ev.created_at,
                created_at_ts,
                location: ev.location,
                time: ev.time_ms,
                world_name,
                group_name,
                event_id: seq_to_row_id(ev.seq),
                event_type: ev.event_type,
            });
        }

        if scoped.is_empty() || limit == 0 {
            return Ok(scoped);
        }

        let mut group_ids = Vec::with_capacity(scoped.len());
        let mut current_group = 0usize;
        for (i, ev) in scoped.iter().enumerate() {
            if i == 0 {
                current_group = 1;
            } else {
                let prev = &scoped[i - 1];
                let gap = ev.created_at_ts.saturating_sub(prev.created_at_ts);
                let is_join_leave_pair =
                    prev.event_type == "OnPlayerJoined" && ev.event_type == "OnPlayerLeft";
                if ev.location != prev.location || (gap > 3_600_000 && !is_join_leave_pair) {
                    current_group += 1;
                }
            }
            group_ids.push(current_group);
        }

        let min_group = current_group.saturating_sub(limit) + 1;
        Ok(scoped
            .into_iter()
            .zip(group_ids)
            .filter(|(_, gid)| *gid >= min_group)
            .map(|(ev, _)| ev)
            .collect())
    })
}
