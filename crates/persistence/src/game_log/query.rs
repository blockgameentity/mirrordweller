use std::collections::{BTreeSet, HashMap};

use chrono::Utc;
use vrcx_0_store_fjall::repos::GameLogKind;

use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

use super::store_helpers::{
    canonical_owner, query_owners, record_sort_created_asc, record_sort_id_asc,
    record_sort_id_desc, scan_all_primary_owners, scan_kind, scan_location, scan_world,
    seq_to_row_id,
};
use super::types::{
    GameLogEventEntry, GameLogExternalEntry, GameLogJoinLeaveEntry, GameLogJoinLeaveSnapshot,
    GameLogLocationEntry, GameLogLocationSnapshot, GameLogPreviousInstanceGroupOutput,
    GameLogPreviousInstanceWorldOutput, GameLogVisitSpan, SessionEventRow,
    SessionLocationSegmentRow, SessionPlayerDurationRow,
};

pub fn get_user_id_from_display_name(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    display_name: &str,
) -> Result<String, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::JoinLeave, None)?
                .into_iter()
                .map(|(_, r)| r)
                .filter(|r| r.display_name == display_name && !r.user_id.is_empty())
                .collect();
        rows.sort_by(record_sort_id_desc);
        Ok(rows
            .into_iter()
            .next()
            .map(|r| r.user_id)
            .unwrap_or_default())
    })
}

pub fn get_location_before_or_at(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    created_at: &str,
) -> Result<Option<GameLogLocationSnapshot>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::Location, None)?
                .into_iter()
                .map(|(_, r)| r)
                .filter(|r| r.created_at.as_str() <= created_at)
                .collect();
        rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(rows.into_iter().next().map(|r| GameLogLocationSnapshot {
            created_at: r.created_at,
            location: r.location,
            world_id: r.world_id,
            world_name: r.world_name,
            group_name: r.group_name,
        }))
    })
}

pub fn get_visit_span_at(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    at: &str,
) -> Result<Option<GameLogVisitSpan>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let all: Vec<_> = scan_kind(store, &query_owners(&owner), GameLogKind::Location, None)?
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        let best = all
            .iter()
            .filter(|r| r.created_at.as_str() <= at)
            .max_by(|a, b| a.created_at.cmp(&b.created_at));
        let Some(best) = best else {
            return Ok(None);
        };
        let latest = !all.iter().any(|r| r.created_at > best.created_at);
        Ok(Some(GameLogVisitSpan {
            created_at: best.created_at.clone(),
            world_id: best.world_id.clone(),
            time_ms: best.time_ms.max(0),
            latest,
        }))
    })
}

pub fn get_previous_instances_by_group_id(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    group_id: &str,
) -> Result<Vec<GameLogPreviousInstanceGroupOutput>, Error> {
    let owner = canonical_owner(owner_user_id);
    let needle = group_id.trim().to_ascii_lowercase();
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::Location, None)?
                .into_iter()
                .map(|(_, r)| r)
                .filter(|r| r.location.to_ascii_lowercase().contains(&needle))
                .collect();
        rows.sort_by(record_sort_id_desc);

        let mut by_location = HashMap::<String, GameLogPreviousInstanceGroupOutput>::new();
        let mut location_order = Vec::<String>::new();
        for rec in rows {
            if !by_location.contains_key(&rec.location) {
                location_order.push(rec.location.clone());
            }
            let time = rec.time_ms
                + by_location
                    .get(&rec.location)
                    .map(|output| output.time)
                    .unwrap_or_default();
            by_location.insert(
                rec.location.clone(),
                GameLogPreviousInstanceGroupOutput {
                    created_at: rec.created_at,
                    group_name: rec.group_name,
                    location: rec.location,
                    time,
                    world_name: rec.world_name,
                },
            );
        }
        Ok(location_order
            .into_iter()
            .filter_map(|location| by_location.remove(&location))
            .collect())
    })
}

pub fn get_previous_instances_by_world_id(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    world_id: &str,
) -> Result<Vec<GameLogPreviousInstanceWorldOutput>, Error> {
    let owner = canonical_owner(owner_user_id);
    let world_id = world_id.trim();
    db.with_store(|store| {
        let mut rows: Vec<_> = scan_world(
            store,
            &query_owners(&owner),
            world_id,
            Some(GameLogKind::Location),
        )?
        .into_iter()
        .map(|(_, r)| r)
        .collect();
        rows.sort_by(record_sort_id_desc);
        Ok(rows
            .into_iter()
            .map(|r| GameLogPreviousInstanceWorldOutput {
                created_at: r.created_at,
                group_name: r.group_name,
                id: seq_to_row_id(r.seq),
                location: r.location,
                time: r.time_ms,
                world_name: r.world_name,
            })
            .collect())
    })
}

pub fn get_join_leave_entries_for_location_range(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    location: &str,
    after_date: &str,
    before_date: &str,
) -> Result<Vec<GameLogJoinLeaveSnapshot>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let owners = query_owners(&owner);
        get_join_leave_entries_inner(store, &owners, location, after_date, before_date)
    })
}

pub fn get_join_leave_entries_for_location_range_unscoped(
    db: &DatabaseService,
    location: &str,
    after_date: &str,
    before_date: &str,
) -> Result<Vec<GameLogJoinLeaveSnapshot>, Error> {
    db.with_store(|store| {
        let owned = scan_all_primary_owners(store)?;
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        get_join_leave_entries_inner(store, &refs, location, after_date, before_date)
    })
}

fn get_join_leave_entries_inner(
    store: &vrcx_0_store_fjall::FjallStore,
    owners: &[&str],
    location: &str,
    after_date: &str,
    before_date: &str,
) -> Result<Vec<GameLogJoinLeaveSnapshot>, Error> {
    let mut rows: Vec<_> = scan_location(store, owners, location, Some(GameLogKind::JoinLeave))?
        .into_iter()
        .map(|(_, r)| r)
        .filter(|r| r.created_at.as_str() >= after_date && r.created_at.as_str() <= before_date)
        .collect();
    rows.sort_by(record_sort_created_asc);
    Ok(rows
        .into_iter()
        .map(|r| GameLogJoinLeaveSnapshot {
            id: seq_to_row_id(r.seq),
            created_at: r.created_at,
            event_type: r.event_type,
            display_name: r.display_name,
            user_id: r.user_id,
            time: r.time_ms,
        })
        .collect())
}

pub fn get_session_location_segments(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    before_id: Option<i64>,
    limit: i64,
) -> Result<Vec<SessionLocationSegmentRow>, Error> {
    let owner = canonical_owner(owner_user_id);
    let max = usize::try_from(limit.max(0)).unwrap_or(0);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::Location, None)?
                .into_iter()
                .map(|(_, r)| r)
                .filter(|r| before_id.is_none_or(|b| seq_to_row_id(r.seq) < b))
                .collect();
        rows.sort_by(record_sort_id_desc);
        rows.truncate(max);
        Ok(rows
            .into_iter()
            .map(|r| SessionLocationSegmentRow {
                id: seq_to_row_id(r.seq),
                created_at: r.created_at,
                location: r.location,
                world_id: r.world_id,
                world_name: r.world_name,
                time: r.time_ms,
                group_name: r.group_name,
            })
            .collect())
    })
}

pub fn get_session_location_segments_by_date_range(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    after_date: &str,
    before_date: &str,
    limit: i64,
) -> Result<Vec<SessionLocationSegmentRow>, Error> {
    let owner = canonical_owner(owner_user_id);
    let max = usize::try_from(limit.max(0)).unwrap_or(0);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::Location, None)?
                .into_iter()
                .map(|(_, r)| r)
                .filter(|r| {
                    r.created_at.as_str() >= after_date && r.created_at.as_str() <= before_date
                })
                .collect();
        rows.sort_by(record_sort_id_desc);
        rows.truncate(max);
        Ok(rows
            .into_iter()
            .map(|r| SessionLocationSegmentRow {
                id: seq_to_row_id(r.seq),
                created_at: r.created_at,
                location: r.location,
                world_id: r.world_id,
                world_name: r.world_name,
                time: r.time_ms,
                group_name: r.group_name,
            })
            .collect())
    })
}

pub fn get_session_events_for_range(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    after_date: &str,
    before_date: &str,
) -> Result<Vec<SessionEventRow>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let owners = query_owners(&owner);
        let mut rows = Vec::new();
        let mut jl: Vec<_> = scan_kind(store, &owners, GameLogKind::JoinLeave, None)?
            .into_iter()
            .map(|(_, r)| r)
            .filter(|r| r.created_at.as_str() >= after_date && r.created_at.as_str() <= before_date)
            .collect();
        jl.sort_by(record_sort_created_asc);
        for r in jl {
            rows.push(SessionEventRow {
                row_id: seq_to_row_id(r.seq),
                event_type: r.event_type,
                created_at: r.created_at,
                display_name: r.display_name,
                user_id: r.user_id,
                location: r.location,
                video_url: None,
                video_name: None,
                video_id: None,
            });
        }
        let mut vp: Vec<_> = scan_kind(store, &owners, GameLogKind::VideoPlay, None)?
            .into_iter()
            .map(|(_, r)| r)
            .filter(|r| r.created_at.as_str() >= after_date && r.created_at.as_str() <= before_date)
            .collect();
        vp.sort_by(record_sort_created_asc);
        for r in vp {
            rows.push(SessionEventRow {
                row_id: seq_to_row_id(r.seq),
                event_type: "VideoPlay".to_string(),
                created_at: r.created_at,
                video_url: Some(r.video_url),
                video_name: Some(r.video_name),
                video_id: Some(r.video_id),
                display_name: r.display_name,
                user_id: r.user_id,
                location: r.location,
            });
        }
        Ok(rows)
    })
}

pub fn get_session_player_duration_rows(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    locations: &[String],
) -> Result<Vec<SessionPlayerDurationRow>, Error> {
    let locations: BTreeSet<&str> = locations
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if locations.is_empty() {
        return Ok(Vec::new());
    }
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let owners = query_owners(&owner);
        let mut rows = Vec::new();
        for loc in locations {
            for (_, r) in scan_location(store, &owners, loc, Some(GameLogKind::JoinLeave))? {
                if r.event_type == "OnPlayerLeft" {
                    rows.push(r);
                }
            }
        }
        rows.sort_by(record_sort_created_asc);
        Ok(rows
            .into_iter()
            .map(|r| SessionPlayerDurationRow {
                created_at: r.created_at,
                location: r.location,
                display_name: r.display_name,
                user_id: r.user_id,
                time: r.time_ms,
            })
            .collect())
    })
}

pub fn get_game_log_events(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Vec<GameLogEventEntry>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let mut rows: Vec<_> = scan_kind(store, &query_owners(&owner), GameLogKind::Event, None)?
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        rows.sort_by(record_sort_id_asc);
        Ok(rows
            .into_iter()
            .map(|r| GameLogEventEntry {
                created_at: r.created_at,
                data: r.data,
            })
            .collect())
    })
}

pub fn get_game_log_locations(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Vec<GameLogLocationEntry>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::Location, None)?
                .into_iter()
                .map(|(_, r)| r)
                .collect();
        rows.sort_by(record_sort_id_asc);
        Ok(rows
            .into_iter()
            .map(|r| GameLogLocationEntry {
                created_at: r.created_at,
                location: r.location,
                world_id: r.world_id,
                world_name: r.world_name,
                time: r.time_ms,
                group_name: r.group_name,
            })
            .collect())
    })
}

pub fn get_last_game_log_location(
    db: &DatabaseService,
) -> Result<Option<GameLogLocationEntry>, Error> {
    db.with_store(|store| {
        let owned = scan_all_primary_owners(store)?;
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let mut rows: Vec<_> = scan_kind(store, &refs, GameLogKind::Location, None)?
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        rows.sort_by(record_sort_id_desc);
        Ok(rows.into_iter().next().map(|r| GameLogLocationEntry {
            created_at: r.created_at,
            location: r.location,
            world_id: r.world_id,
            world_name: r.world_name,
            time: r.time_ms,
            group_name: r.group_name,
        }))
    })
}

pub fn get_game_log_join_leave(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Vec<GameLogJoinLeaveEntry>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::JoinLeave, None)?
                .into_iter()
                .map(|(_, r)| r)
                .collect();
        rows.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(rows
            .into_iter()
            .map(|r| GameLogJoinLeaveEntry {
                created_at: r.created_at,
                event_type: r.event_type,
                display_name: r.display_name,
                location: r.location,
                user_id: r.user_id,
                world_name: String::new(),
                time: r.time_ms,
            })
            .collect())
    })
}

pub fn get_game_log_externals(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Vec<GameLogExternalEntry>, Error> {
    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let mut rows: Vec<_> =
            scan_kind(store, &query_owners(&owner), GameLogKind::External, None)?
                .into_iter()
                .map(|(_, r)| r)
                .collect();
        rows.sort_by(record_sort_id_asc);
        Ok(rows
            .into_iter()
            .map(|r| GameLogExternalEntry {
                created_at: r.created_at,
                message: r.message,
                display_name: r.display_name,
                user_id: r.user_id,
                location: r.location,
            })
            .collect())
    })
}

pub fn game_log_location_table_exists(db: &DatabaseService) -> Result<bool, Error> {
    db.store()?;
    Ok(true)
}

pub fn get_last_game_log_date(db: &DatabaseService) -> Result<String, Error> {
    let now = Utc::now();
    let now_string = now.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let date_offset = (now - chrono::Duration::days(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();

    let latest = db.with_store(|store| {
        let owned = scan_all_primary_owners(store)?;
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let mut dates = Vec::new();
        for kind in [
            GameLogKind::Location,
            GameLogKind::JoinLeave,
            GameLogKind::PortalSpawn,
            GameLogKind::Event,
            GameLogKind::VideoPlay,
            GameLogKind::ResourceLoad,
        ] {
            for (_, r) in scan_kind(store, &refs, kind, Some(1))? {
                if !r.created_at.is_empty() {
                    dates.push(r.created_at);
                }
            }
        }
        dates.sort();
        Ok(dates.pop())
    })?;

    let Some(latest) = latest else {
        return Ok(now_string);
    };
    if latest > date_offset && latest < now_string {
        Ok(latest)
    } else {
        Ok(now_string)
    }
}
