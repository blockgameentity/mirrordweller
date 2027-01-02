use std::collections::{BTreeMap, HashSet};

use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord};

use crate::ownership::OwnerId;

use super::super::store_helpers::{
    canonical_owner, query_owners, record_sort_created_asc, record_sort_desc, record_sort_id_asc,
    record_sort_id_desc, scan_kind, scan_location, scan_user, scan_world, seq_to_row_id,
};
use super::*;

fn non_negative_limit(requested: Option<i64>, default_value: i64) -> i64 {
    requested.unwrap_or(default_value).max(0)
}

fn limit_usize(limit: i64) -> usize {
    usize::try_from(limit).unwrap_or(usize::MAX)
}

fn normalized_list(values: &[String]) -> Vec<String> {
    values
        .iter()
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .collect()
}

fn contains_ci(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(needle_lower)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowQueryMode {
    ByLocation,
    Lookup,
    Search,
}

impl RowQueryMode {
    fn of(query: &GameLogQuery) -> Self {
        match query {
            GameLogQuery::RowsByLocation { .. } => Self::ByLocation,
            GameLogQuery::LookupRows { .. } => Self::Lookup,
            _ => Self::Search,
        }
    }

    fn filters(self, query: &GameLogQuery) -> &[String] {
        match query {
            GameLogQuery::RowsByLocation { filters, .. }
            | GameLogQuery::LookupRows { filters, .. }
            | GameLogQuery::SearchRows { filters, .. } => filters,
            _ => &[],
        }
    }

    fn vip_list(self, query: &GameLogQuery) -> &[String] {
        match query {
            GameLogQuery::RowsByLocation { vip_list, .. }
            | GameLogQuery::LookupRows { vip_list, .. }
            | GameLogQuery::SearchRows { vip_list, .. } => vip_list,
            _ => &[],
        }
    }

    fn limits(self, query: &GameLogQuery) -> (Option<i64>, Option<i64>) {
        match query {
            GameLogQuery::RowsByLocation {
                max_entries,
                max_rows,
                ..
            }
            | GameLogQuery::LookupRows {
                max_entries,
                max_rows,
                ..
            }
            | GameLogQuery::SearchRows {
                max_entries,
                max_rows,
                ..
            } => (*max_entries, *max_rows),
            _ => (None, None),
        }
    }

    fn output(self, rows: Vec<GameLogRowOutput>) -> GameLogQueryOutput {
        match self {
            Self::ByLocation => GameLogQueryOutput::RowsByLocation(rows),
            Self::Lookup => GameLogQueryOutput::LookupRows(rows),
            Self::Search => GameLogQueryOutput::SearchRows(rows),
        }
    }
}

fn location_matches(location: &str, instance_id: &str) -> bool {
    if instance_id.starts_with("wrld_")
        && instance_id.is_ascii()
        && !instance_id.bytes().any(|b| b.is_ascii_uppercase())
    {
        location.starts_with(instance_id)
    } else {
        contains_ci(location, &instance_id.to_lowercase())
    }
}

pub fn game_log_query(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    query: GameLogQuery,
) -> Result<GameLogQueryOutput, Error> {
    if let GameLogQuery::PreviousInstancesByGroupId { group_id } = &query {
        return Ok(GameLogQueryOutput::PreviousInstancesByGroupId(
            get_previous_instances_by_group_id(db, owner_user_id, group_id.trim())?,
        ));
    }
    if let GameLogQuery::PreviousInstancesByWorldId { world_id } = &query {
        return Ok(GameLogQueryOutput::PreviousInstancesByWorldId(
            get_previous_instances_by_world_id(db, owner_user_id, world_id.trim())?,
        ));
    }

    ensure_game_log_tables(db)?;
    let owner = canonical_owner(owner_user_id);

    db.with_store(|store| {
        let owners = query_owners(&owner);
        match query {
            GameLogQuery::PreviousInstancesByGroupId { .. }
            | GameLogQuery::PreviousInstancesByWorldId { .. } => unreachable!(),
            GameLogQuery::RecentDatabase {
                date_offset,
                max_table_size,
            } => {
                let limit = limit_usize(non_negative_limit(max_table_size, 500));
                let date_offset = date_offset.trim();
                let mut rows = Vec::new();
                for kind in [
                    GameLogKind::Location,
                    GameLogKind::JoinLeave,
                    GameLogKind::PortalSpawn,
                    GameLogKind::VideoPlay,
                    GameLogKind::ResourceLoad,
                    GameLogKind::Event,
                    GameLogKind::External,
                ] {
                    let mut kind_rows: Vec<_> = scan_kind(store, &owners, kind, None)?
                        .into_iter()
                        .map(|(_, r)| r)
                        .filter(|r| r.created_at.as_str() >= date_offset)
                        .collect();
                    kind_rows.sort_by(record_sort_desc);
                    kind_rows.truncate(limit);
                    for r in kind_rows {
                        rows.push(game_log_row_from_record(&r, true));
                    }
                }
                rows.sort_by(|a, b| a.created_at.cmp(&b.created_at));
                if rows.len() > limit {
                    rows.drain(0..rows.len() - limit);
                }
                Ok(GameLogQueryOutput::RecentDatabase(rows))
            }
            GameLogQuery::RowsByLocation { .. }
            | GameLogQuery::LookupRows { .. }
            | GameLogQuery::SearchRows { .. } => {
                let mode = RowQueryMode::of(&query);
                let include_extra = mode != RowQueryMode::ByLocation;
                let filters = normalized_list(mode.filters(&query));
                let flags = game_log_filter_flags(&filters, include_extra);
                let vip_set: HashSet<String> =
                    normalized_list(mode.vip_list(&query)).into_iter().collect();
                let (requested_entries, requested_rows) = mode.limits(&query);
                let max_entries = non_negative_limit(requested_entries, 500);
                let max_rows = non_negative_limit(requested_rows, max_entries).min(max_entries);
                let per_table = limit_usize(max_entries);
                let max_rows_usize = limit_usize(max_rows);

                let vip_ok = |uid: &str| vip_set.is_empty() || vip_set.contains(uid);
                let mut collected: Vec<GameLogRecord> = Vec::new();

                let mut push_kind = |kind: GameLogKind,
                                     pred: &dyn Fn(&GameLogRecord) -> bool|
                 -> Result<(), Error> {
                    let mut list: Vec<_> = scan_kind(store, &owners, kind, None)?
                        .into_iter()
                        .map(|(_, r)| r)
                        .filter(pred)
                        .collect();
                    list.sort_by(record_sort_desc);
                    list.truncate(per_table);
                    collected.extend(list);
                    Ok(())
                };

                match &query {
                    GameLogQuery::RowsByLocation {
                        instance_id,
                        current_user_id,
                        ..
                    } => {
                        let instance_id = instance_id.trim();
                        let current_user_id = current_user_id.trim();
                        if flags.location {
                            push_kind(GameLogKind::Location, &|r| {
                                location_matches(&r.location, instance_id)
                            })?;
                        }
                        if flags.onplayerjoined || flags.onplayerleft {
                            push_kind(GameLogKind::JoinLeave, &|r| {
                                location_matches(&r.location, instance_id)
                                    && r.user_id != current_user_id
                                    && vip_ok(&r.user_id)
                                    && ((flags.onplayerjoined && r.event_type == "OnPlayerJoined")
                                        || (flags.onplayerleft && r.event_type == "OnPlayerLeft"))
                            })?;
                        }
                        if flags.portalspawn {
                            push_kind(GameLogKind::PortalSpawn, &|r| {
                                location_matches(&r.location, instance_id) && vip_ok(&r.user_id)
                            })?;
                        }
                        if flags.videoplay {
                            push_kind(GameLogKind::VideoPlay, &|r| {
                                location_matches(&r.location, instance_id) && vip_ok(&r.user_id)
                            })?;
                        }
                        if flags.stringload || flags.imageload {
                            push_kind(GameLogKind::ResourceLoad, &|r| {
                                location_matches(&r.location, instance_id)
                                    && (flags.stringload || r.resource_type != "StringLoad")
                                    && (flags.imageload || r.resource_type != "ImageLoad")
                            })?;
                        }
                    }
                    GameLogQuery::LookupRows { .. } => {
                        if flags.location {
                            push_kind(GameLogKind::Location, &|_| true)?;
                        }
                        if flags.onplayerjoined || flags.onplayerleft {
                            push_kind(GameLogKind::JoinLeave, &|r| {
                                vip_ok(&r.user_id)
                                    && ((flags.onplayerjoined && r.event_type == "OnPlayerJoined")
                                        || (flags.onplayerleft && r.event_type == "OnPlayerLeft"))
                            })?;
                        }
                        if flags.portalspawn {
                            push_kind(GameLogKind::PortalSpawn, &|r| vip_ok(&r.user_id))?;
                        }
                        if flags.event {
                            push_kind(GameLogKind::Event, &|_| true)?;
                        }
                        if flags.external {
                            push_kind(GameLogKind::External, &|r| vip_ok(&r.user_id))?;
                        }
                        if flags.videoplay {
                            push_kind(GameLogKind::VideoPlay, &|r| vip_ok(&r.user_id))?;
                        }
                        if flags.stringload || flags.imageload {
                            push_kind(GameLogKind::ResourceLoad, &|r| {
                                (flags.stringload || r.resource_type != "StringLoad")
                                    && (flags.imageload || r.resource_type != "ImageLoad")
                            })?;
                        }
                    }
                    GameLogQuery::SearchRows {
                        search,
                        current_user_id,
                        ..
                    } => {
                        let needle = search.trim().to_lowercase();
                        let current_user_id = current_user_id.trim();
                        if flags.location {
                            push_kind(GameLogKind::Location, &|r| {
                                contains_ci(&r.world_name, &needle)
                                    || contains_ci(&r.group_name, &needle)
                            })?;
                        }
                        if flags.onplayerjoined || flags.onplayerleft {
                            push_kind(GameLogKind::JoinLeave, &|r| {
                                (contains_ci(&r.display_name, &needle)
                                    || contains_ci(&r.user_id, &needle))
                                    && r.user_id != current_user_id
                                    && vip_ok(&r.user_id)
                                    && ((flags.onplayerjoined && r.event_type == "OnPlayerJoined")
                                        || (flags.onplayerleft && r.event_type == "OnPlayerLeft"))
                            })?;
                        }
                        if flags.portalspawn {
                            push_kind(GameLogKind::PortalSpawn, &|r| {
                                (contains_ci(&r.display_name, &needle)
                                    || contains_ci(&r.user_id, &needle)
                                    || contains_ci(&r.world_name, &needle))
                                    && vip_ok(&r.user_id)
                            })?;
                        }
                        if flags.event {
                            push_kind(GameLogKind::Event, &|r| contains_ci(&r.data, &needle))?;
                        }
                        if flags.external {
                            push_kind(GameLogKind::External, &|r| {
                                (contains_ci(&r.display_name, &needle)
                                    || contains_ci(&r.user_id, &needle)
                                    || contains_ci(&r.message, &needle))
                                    && vip_ok(&r.user_id)
                            })?;
                        }
                        if flags.videoplay {
                            push_kind(GameLogKind::VideoPlay, &|r| {
                                (contains_ci(&r.video_url, &needle)
                                    || contains_ci(&r.video_name, &needle)
                                    || contains_ci(&r.display_name, &needle)
                                    || contains_ci(&r.user_id, &needle))
                                    && vip_ok(&r.user_id)
                            })?;
                        }
                        if flags.stringload || flags.imageload {
                            push_kind(GameLogKind::ResourceLoad, &|r| {
                                contains_ci(&r.resource_url, &needle)
                                    && (flags.stringload || r.resource_type != "StringLoad")
                                    && (flags.imageload || r.resource_type != "ImageLoad")
                            })?;
                        }
                    }
                    _ => unreachable!(),
                }

                collected.sort_by(record_sort_desc);
                collected.truncate(max_rows_usize);
                let out = collected
                    .iter()
                    .map(|r| game_log_row_from_record(r, include_extra))
                    .collect();
                Ok(mode.output(out))
            }
            GameLogQuery::LastVisit {
                world_id,
                current_world_match,
            } => {
                let world_id = world_id.trim();
                let count = if current_world_match { 2 } else { 1 };
                let mut rows: Vec<_> =
                    scan_world(store, &owners, world_id, Some(GameLogKind::Location))?
                        .into_iter()
                        .map(|(_, r)| r)
                        .collect();
                rows.sort_by(record_sort_id_desc);
                rows.truncate(count);
                Ok(GameLogQueryOutput::LastVisit(
                    rows.last()
                        .map(|r| GameLogLastVisitOutput {
                            created_at: r.created_at.clone(),
                            world_id: r.world_id.clone(),
                        })
                        .unwrap_or_default(),
                ))
            }
            GameLogQuery::VisitCount { world_id } => {
                let world_id = world_id.trim().to_string();
                let locations: HashSet<String> =
                    scan_world(store, &owners, &world_id, Some(GameLogKind::Location))?
                        .into_iter()
                        .map(|(_, r)| r.location)
                        .collect();
                Ok(GameLogQueryOutput::VisitCount(GameLogVisitCountOutput {
                    visit_count: locations.len() as i64,
                    world_id,
                }))
            }
            GameLogQuery::TimeSpentInWorld { world_id } => {
                let world_id = world_id.trim().to_string();
                let time_spent: i64 =
                    scan_world(store, &owners, &world_id, Some(GameLogKind::Location))?
                        .into_iter()
                        .map(|(_, r)| r.time_ms)
                        .sum();
                Ok(GameLogQueryOutput::TimeSpentInWorld(
                    GameLogWorldTimeSpentOutput {
                        time_spent,
                        world_id,
                    },
                ))
            }
            GameLogQuery::LastGroupVisit { group_id } => {
                let needle = group_id.trim().to_lowercase();
                let mut rows: Vec<_> = scan_kind(store, &owners, GameLogKind::Location, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| contains_ci(&r.location, &needle))
                    .collect();
                rows.sort_by(record_sort_id_desc);
                Ok(GameLogQueryOutput::LastGroupVisit(
                    GameLogLastGroupVisitOutput {
                        created_at: rows
                            .first()
                            .map(|r| r.created_at.clone())
                            .unwrap_or_default(),
                    },
                ))
            }
            GameLogQuery::LastSeen {
                user_id,
                display_name,
                in_current_world,
            } => {
                let user_id = user_id.trim().to_string();
                let display_name = display_name.trim();
                let count = if in_current_world { 2 } else { 1 };
                let mut rows: Vec<_> = scan_kind(store, &owners, GameLogKind::JoinLeave, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| r.user_id == user_id || r.display_name == display_name)
                    .collect();
                rows.sort_by(record_sort_id_desc);
                rows.truncate(count);
                Ok(GameLogQueryOutput::LastSeen(
                    rows.last()
                        .map(|r| GameLogLastSeenOutput {
                            created_at: r.created_at.clone(),
                            user_id: if r.user_id.is_empty() {
                                user_id
                            } else {
                                r.user_id.clone()
                            },
                        })
                        .unwrap_or_default(),
                ))
            }
            GameLogQuery::JoinCount {
                user_id,
                display_name,
            } => {
                let user_id = user_id.trim().to_string();
                let display_name = display_name.trim();
                let locations: HashSet<String> =
                    scan_kind(store, &owners, GameLogKind::JoinLeave, None)?
                        .into_iter()
                        .map(|(_, r)| r)
                        .filter(|r| {
                            r.event_type == "OnPlayerJoined"
                                && (r.user_id == user_id || r.display_name == display_name)
                        })
                        .map(|r| r.location)
                        .collect();
                Ok(GameLogQueryOutput::JoinCount(GameLogJoinCountOutput {
                    join_count: locations.len() as i64,
                    user_id,
                }))
            }
            GameLogQuery::TimeSpent {
                user_id,
                display_name,
            } => {
                let user_id = user_id.trim().to_string();
                let display_name = display_name.trim();
                let time_spent: i64 = scan_kind(store, &owners, GameLogKind::JoinLeave, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| {
                        r.event_type == "OnPlayerLeft"
                            && (r.user_id == user_id || r.display_name == display_name)
                    })
                    .map(|r| r.time_ms)
                    .sum();
                Ok(GameLogQueryOutput::TimeSpent(GameLogUserTimeSpentOutput {
                    time_spent,
                    user_id,
                }))
            }
            GameLogQuery::UserStats {
                user_id,
                display_name,
                in_current_world,
            } => {
                let user_id = user_id.trim().to_string();
                let display_name = display_name.trim();
                let count = if in_current_world { 2 } else { 1 };
                let all: Vec<_> = scan_kind(store, &owners, GameLogKind::JoinLeave, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .collect();
                let mut matching: Vec<_> = all
                    .iter()
                    .filter(|r| r.user_id == user_id || r.display_name == display_name)
                    .collect();
                matching.sort_by(|a, b| record_sort_id_desc(a, b));
                let last_seen = matching
                    .iter()
                    .take(count)
                    .next_back()
                    .map(|r| r.created_at.clone())
                    .unwrap_or_default();
                let time_spent: i64 = matching
                    .iter()
                    .filter(|r| r.event_type == "OnPlayerLeft")
                    .map(|r| r.time_ms)
                    .sum();
                let locs: HashSet<&str> = matching
                    .iter()
                    .filter(|r| !r.location.is_empty())
                    .map(|r| r.location.as_str())
                    .collect();
                let mut prev_map = BTreeMap::<String, String>::new();
                for r in &all {
                    if r.user_id == user_id
                        && !r.display_name.is_empty()
                        && r.display_name != display_name
                    {
                        let entry = prev_map.entry(r.display_name.clone()).or_default();
                        if r.created_at > *entry {
                            *entry = r.created_at.clone();
                        }
                    }
                }
                let mut previous_display_names: Vec<GameLogPreviousDisplayNameOutput> = prev_map
                    .into_iter()
                    .map(
                        |(display_name, created_at)| GameLogPreviousDisplayNameOutput {
                            display_name,
                            created_at,
                        },
                    )
                    .collect();
                previous_display_names.sort_by(|a, b| b.created_at.cmp(&a.created_at));
                Ok(GameLogQueryOutput::UserStats(GameLogUserStatsOutput {
                    time_spent,
                    last_seen,
                    join_count: locs.len() as i64,
                    user_id,
                    previous_display_names,
                }))
            }
            GameLogQuery::AllUserStats {
                user_ids,
                display_names,
            } => {
                let user_set: HashSet<String> = normalized_list(&user_ids).into_iter().collect();
                let name_set: HashSet<String> =
                    normalized_list(&display_names).into_iter().collect();
                if user_set.is_empty() && name_set.is_empty() {
                    return Ok(GameLogQueryOutput::AllUserStats(Vec::new()));
                }
                struct Acc {
                    last_seen: String,
                    time_spent: i64,
                    locations: HashSet<String>,
                    max_id: i64,
                }
                let mut grouped = BTreeMap::<(String, String), Acc>::new();
                for (_, r) in scan_kind(store, &owners, GameLogKind::JoinLeave, None)? {
                    if !user_set.contains(&r.user_id) && !name_set.contains(&r.display_name) {
                        continue;
                    }
                    let row_id = seq_to_row_id(r.seq);
                    let key = (r.user_id, r.display_name);
                    let acc = grouped.entry(key).or_insert_with(|| Acc {
                        last_seen: r.created_at.clone(),
                        time_spent: 0,
                        locations: HashSet::new(),
                        max_id: row_id,
                    });
                    if row_id >= acc.max_id {
                        acc.max_id = row_id;
                        acc.last_seen = r.created_at;
                    }
                    acc.time_spent += r.time_ms;
                    acc.locations.insert(r.location);
                }
                let mut out: Vec<GameLogAllUserStatsOutput> = grouped
                    .into_iter()
                    .map(|((user_id, display_name), acc)| GameLogAllUserStatsOutput {
                        last_seen: acc.last_seen,
                        user_id,
                        time_spent: acc.time_spent,
                        join_count: acc.locations.len() as i64,
                        display_name,
                    })
                    .collect();
                out.sort_by(|a, b| b.user_id.cmp(&a.user_id));
                Ok(GameLogQueryOutput::AllUserStats(out))
            }
            GameLogQuery::LastDate {} => {
                let mut dates = Vec::new();
                for kind in [
                    GameLogKind::Location,
                    GameLogKind::JoinLeave,
                    GameLogKind::PortalSpawn,
                    GameLogKind::Event,
                    GameLogKind::VideoPlay,
                    GameLogKind::ResourceLoad,
                ] {
                    for (_, r) in scan_kind(store, &owners, kind, Some(1))? {
                        if !r.created_at.is_empty() {
                            dates.push(r.created_at);
                        }
                    }
                }
                dates.sort();
                Ok(GameLogQueryOutput::LastDate(
                    dates.pop().unwrap_or_default(),
                ))
            }
            GameLogQuery::PlayersFromInstanceRows { location } => {
                let mut rows: Vec<_> = scan_location(
                    store,
                    &owners,
                    location.trim(),
                    Some(GameLogKind::JoinLeave),
                )?
                .into_iter()
                .map(|(_, r)| r)
                .collect();
                rows.sort_by(record_sort_id_asc);
                Ok(GameLogQueryOutput::PlayersFromInstanceRows(
                    rows.into_iter()
                        .map(|r| GameLogInstancePlayerEventOutput {
                            row_id: seq_to_row_id(r.seq),
                            created_at: r.created_at,
                            display_name: r.display_name,
                            user_id: r.user_id,
                            time: r.time_ms,
                            r#type: r.event_type,
                        })
                        .collect(),
                ))
            }
            GameLogQuery::LocationBeforeOrAt { created_at } => {
                let created_at = created_at.trim();
                let mut rows: Vec<_> = scan_kind(store, &owners, GameLogKind::Location, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| r.created_at.as_str() <= created_at)
                    .collect();
                rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
                Ok(GameLogQueryOutput::LocationBeforeOrAt(
                    rows.into_iter()
                        .next()
                        .map(|r| GameLogLocationBeforeOutput {
                            created_at: r.created_at,
                            location: r.location,
                            world_id: r.world_id,
                            world_name: r.world_name,
                            group_name: r.group_name,
                        }),
                ))
            }
            GameLogQuery::JoinLeaveRange {
                location,
                after_date,
                before_date,
            } => {
                let location = location.trim();
                let after_date = after_date.trim();
                let before_date = before_date.trim();
                let mut rows: Vec<_> =
                    scan_location(store, &owners, location, Some(GameLogKind::JoinLeave))?
                        .into_iter()
                        .map(|(_, r)| r)
                        .filter(|r| {
                            r.created_at.as_str() >= after_date
                                && r.created_at.as_str() <= before_date
                        })
                        .collect();
                rows.sort_by(record_sort_created_asc);
                Ok(GameLogQueryOutput::JoinLeaveRange(
                    rows.into_iter()
                        .map(|r| GameLogJoinLeaveRangeOutput {
                            created_at: r.created_at,
                            r#type: r.event_type,
                            display_name: r.display_name,
                            user_id: r.user_id,
                        })
                        .collect(),
                ))
            }
            GameLogQuery::PlayerDetailFromInstance { location } => {
                let mut rows: Vec<_> = scan_location(
                    store,
                    &owners,
                    location.trim(),
                    Some(GameLogKind::JoinLeave),
                )?
                .into_iter()
                .map(|(_, r)| r)
                .filter(|r| r.event_type == "OnPlayerLeft")
                .collect();
                rows.sort_by(record_sort_created_asc);
                Ok(GameLogQueryOutput::PlayerDetailFromInstance(
                    rows.into_iter()
                        .map(|r| GameLogPlayerDetailOutput {
                            created_at: r.created_at,
                            display_name: r.display_name,
                            user_id: r.user_id,
                            time: r.time_ms,
                        })
                        .collect(),
                ))
            }
            GameLogQuery::PreviousDisplayNamesByUserId { user_id } => {
                let mut rows: Vec<_> =
                    scan_user(store, &owners, user_id.trim(), Some(GameLogKind::JoinLeave))?
                        .into_iter()
                        .map(|(_, r)| r)
                        .collect();
                rows.sort_by(record_sort_id_desc);
                Ok(GameLogQueryOutput::PreviousDisplayNamesByUserId(
                    rows.into_iter()
                        .map(|r| GameLogPreviousDisplayNameOutput {
                            created_at: r.created_at,
                            display_name: r.display_name,
                        })
                        .collect(),
                ))
            }
            GameLogQuery::InstanceTimes {} => Ok(GameLogQueryOutput::InstanceTimes(
                scan_kind(store, &owners, GameLogKind::Location, None)?
                    .into_iter()
                    .map(|(_, r)| GameLogInstanceTimeOutput {
                        location: r.location,
                        time: r.time_ms,
                    })
                    .collect(),
            )),
            GameLogQuery::OnlineSessions { from_date, to_date } => {
                let from_date = from_date.trim();
                let to_date = to_date.trim();
                let all: Vec<_> = scan_kind(store, &owners, GameLogKind::Location, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .collect();
                let mut out = Vec::new();
                if !from_date.is_empty() {
                    if let Some(prev) = all
                        .iter()
                        .filter(|r| r.created_at.as_str() < from_date)
                        .max_by(|a, b| a.created_at.cmp(&b.created_at))
                    {
                        out.push(GameLogOnlineSessionOutput {
                            created_at: prev.created_at.clone(),
                            time: prev.time_ms,
                        });
                    }
                }
                let mut inside: Vec<_> = all
                    .into_iter()
                    .filter(|r| {
                        (from_date.is_empty() || r.created_at.as_str() >= from_date)
                            && (to_date.is_empty() || r.created_at.as_str() < to_date)
                    })
                    .collect();
                inside.sort_by(|a, b| a.created_at.cmp(&b.created_at));
                for r in inside {
                    out.push(GameLogOnlineSessionOutput {
                        created_at: r.created_at,
                        time: r.time_ms,
                    });
                }
                Ok(GameLogQueryOutput::OnlineSessions(out))
            }
            GameLogQuery::OnlineSessionsAfter {
                after_created_at,
                inclusive,
            } => {
                let after = after_created_at.trim();
                let mut rows: Vec<_> = scan_kind(store, &owners, GameLogKind::Location, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| {
                        if inclusive {
                            r.created_at.as_str() >= after
                        } else {
                            r.created_at.as_str() > after
                        }
                    })
                    .collect();
                rows.sort_by(|a, b| a.created_at.cmp(&b.created_at));
                Ok(GameLogQueryOutput::OnlineSessionsAfter(
                    rows.into_iter()
                        .map(|r| GameLogOnlineSessionOutput {
                            created_at: r.created_at,
                            time: r.time_ms,
                        })
                        .collect(),
                ))
            }
            GameLogQuery::InstanceJoinHistory {
                user_id,
                created_at,
            } => {
                let after = created_at.trim();
                let mut rows: Vec<_> =
                    scan_user(store, &owners, user_id.trim(), Some(GameLogKind::JoinLeave))?
                        .into_iter()
                        .map(|(_, r)| r)
                        .filter(|r| r.created_at.as_str() > after)
                        .collect();
                rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
                Ok(GameLogQueryOutput::InstanceJoinHistory(
                    rows.into_iter()
                        .map(|r| GameLogInstanceJoinOutput {
                            created_at: r.created_at,
                            location: r.location,
                        })
                        .collect(),
                ))
            }
            GameLogQuery::WorldNameByWorldId { world_id } => {
                let mut rows: Vec<_> =
                    scan_world(store, &owners, world_id.trim(), Some(GameLogKind::Location))?
                        .into_iter()
                        .map(|(_, r)| r)
                        .collect();
                rows.sort_by(record_sort_id_desc);
                Ok(GameLogQueryOutput::WorldNameByWorldId(
                    rows.into_iter()
                        .next()
                        .map(|r| r.world_name)
                        .unwrap_or_default(),
                ))
            }
            GameLogQuery::UserIdFromDisplayName { display_name } => {
                let name = display_name.trim();
                let mut rows: Vec<_> = scan_kind(store, &owners, GameLogKind::JoinLeave, None)?
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| r.display_name == name && !r.user_id.is_empty())
                    .collect();
                rows.sort_by(record_sort_id_desc);
                Ok(GameLogQueryOutput::UserIdFromDisplayName(
                    rows.into_iter()
                        .next()
                        .map(|r| r.user_id)
                        .unwrap_or_default(),
                ))
            }
        }
    })
}
