use std::collections::HashSet;

use vrcx_0_store_fjall::keys::{parse_iso_to_ms, tagged_ts_key, tags};
use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord, GameLogRepo};
use vrcx_0_store_fjall::{FjallStore, Partition, WriteBatch};

use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

use super::store_helpers::{
    build_record_from_fields, canonical_owner, populate_world_id, query_owners, records_at_ts,
    scan_all_primary_owners,
};
use super::types::{
    GameLogLocationEntry, GameLogLocationTimeUpdate, GameLogWriteBatch, GameLogWriteCount,
};

fn dedup_location(existing: &[GameLogRecord], created_at: &str, location: &str) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::Location
            && r.created_at == created_at
            && r.location == location
    })
}

fn dedup_join_leave(
    existing: &[GameLogRecord],
    created_at: &str,
    event_type: &str,
    display_name: &str,
) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::JoinLeave
            && r.created_at == created_at
            && r.event_type == event_type
            && r.display_name == display_name
    })
}

fn dedup_portal_spawn(existing: &[GameLogRecord], created_at: &str, display_name: &str) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::PortalSpawn
            && r.created_at == created_at
            && r.display_name == display_name
    })
}

fn dedup_video_play(existing: &[GameLogRecord], created_at: &str, video_url: &str) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::VideoPlay
            && r.created_at == created_at
            && r.video_url == video_url
    })
}

fn dedup_resource_load(existing: &[GameLogRecord], created_at: &str, resource_url: &str) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::ResourceLoad
            && r.created_at == created_at
            && r.resource_url == resource_url
    })
}

fn dedup_event(existing: &[GameLogRecord], created_at: &str, data: &str) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::Event && r.created_at == created_at && r.data == data
    })
}

fn dedup_external(existing: &[GameLogRecord], created_at: &str, message: &str) -> bool {
    existing.iter().any(|r| {
        r.effective_kind() == GameLogKind::External
            && r.created_at == created_at
            && r.message == message
    })
}

fn load_existing_cache<'a>(
    store: &FjallStore,
    owner: &str,
    ts_ms: u64,
    cache: &'a mut std::collections::HashMap<u64, Vec<GameLogRecord>>,
) -> Result<&'a mut Vec<GameLogRecord>, Error> {
    if let std::collections::hash_map::Entry::Vacant(e) = cache.entry(ts_ms) {
        let rows = records_at_ts(store, owner, ts_ms)?;
        e.insert(rows);
    }
    Ok(cache.get_mut(&ts_ms).expect("just inserted"))
}

fn load_global_existing_cache<'a>(
    store: &FjallStore,
    all_owners: &[String],
    ts_ms: u64,
    cache: &'a mut std::collections::HashMap<u64, Vec<GameLogRecord>>,
) -> Result<&'a Vec<GameLogRecord>, Error> {
    if let std::collections::hash_map::Entry::Vacant(e) = cache.entry(ts_ms) {
        let mut rows = Vec::new();
        for scope in all_owners {
            rows.extend(records_at_ts(store, scope, ts_ms)?);
        }
        e.insert(rows);
    }
    Ok(cache.get(&ts_ms).expect("just inserted"))
}

pub fn write_batch(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    batch: &GameLogWriteBatch,
) -> Result<GameLogWriteCount, Error> {
    if batch.is_empty() {
        return Ok(GameLogWriteCount::default());
    }

    let owner = canonical_owner(owner_user_id);
    db.with_store(|store| {
        let repo = GameLogRepo::new(store);
        let mut wb = store.batch();
        let all_owners = scan_all_primary_owners(store)?;
        let mut cache = std::collections::HashMap::<u64, Vec<GameLogRecord>>::new();
        let mut global_cache = std::collections::HashMap::<u64, Vec<GameLogRecord>>::new();
        let mut inserted = 0_u64;
        let mut location_times_updated = 0_u64;
        let mut video_names_updated = 0_u64;

        let mut seen_loc = HashSet::<(String, String)>::new();
        for entry in &batch.locations {
            let key = (entry.created_at.clone(), entry.location.clone());
            if !seen_loc.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_location(global_existing, &entry.created_at, &entry.location) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::Location,
                &entry.created_at,
            );
            rec.location = entry.location.clone();
            rec.world_id = entry.world_id.clone();
            rec.world_name = entry.world_name.clone();
            rec.time_ms = entry.time;
            rec.group_name = entry.group_name.clone();
            populate_world_id(&mut rec);
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        for update in &batch.location_time_updates {
            location_times_updated =
                location_times_updated.saturating_add(update_location_time_in_batch(
                    store,
                    &mut wb,
                    &owner,
                    &update.created_at,
                    update.time,
                    &mut cache,
                )?);
        }

        let mut seen_jl = HashSet::<(String, String, String)>::new();
        for entry in &batch.join_leave {
            let key = (
                entry.created_at.clone(),
                entry.event_type.clone(),
                entry.display_name.clone(),
            );
            if !seen_jl.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_join_leave(
                global_existing,
                &entry.created_at,
                &entry.event_type,
                &entry.display_name,
            ) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::JoinLeave,
                &entry.created_at,
            );
            rec.event_type = entry.event_type.clone();
            rec.display_name = entry.display_name.clone();
            rec.location = entry.location.clone();
            rec.user_id = entry.user_id.clone();
            rec.world_name = entry.world_name.clone();
            rec.time_ms = entry.time;
            populate_world_id(&mut rec);
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        let mut seen_ps = HashSet::<(String, String)>::new();
        for entry in &batch.portal_spawns {
            let key = (entry.created_at.clone(), entry.display_name.clone());
            if !seen_ps.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_portal_spawn(global_existing, &entry.created_at, &entry.display_name) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::PortalSpawn,
                &entry.created_at,
            );
            rec.display_name = entry.display_name.clone();
            rec.location = entry.location.clone();
            rec.user_id = entry.user_id.clone();
            rec.instance_id = entry.instance_id.clone();
            rec.world_name = entry.world_name.clone();
            populate_world_id(&mut rec);
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        let mut seen_vp = HashSet::<(String, String)>::new();
        for entry in &batch.video_plays {
            let key = (entry.created_at.clone(), entry.video_url.clone());
            if !seen_vp.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_video_play(global_existing, &entry.created_at, &entry.video_url) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::VideoPlay,
                &entry.created_at,
            );
            rec.video_url = entry.video_url.clone();
            rec.video_name = entry.video_name.clone();
            rec.video_id = entry.video_id.clone();
            rec.location = entry.location.clone();
            rec.display_name = entry.display_name.clone();
            rec.user_id = entry.user_id.clone();
            populate_world_id(&mut rec);
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        for entry in &batch.video_play_names {
            let ts = parse_iso_to_ms(&entry.created_at);
            for scope in query_owners(&owner) {
                let rows = if scope == owner {
                    load_existing_cache(store, scope, ts, &mut cache)?.clone()
                } else {
                    records_at_ts(store, scope, ts)?
                };
                for mut rec in rows {
                    if rec.effective_kind() == GameLogKind::VideoPlay
                        && rec.created_at == entry.created_at
                        && rec.video_url == entry.video_url
                    {
                        rec.video_name = entry.video_name.clone();
                        let pk = tagged_ts_key(tags::PRIMARY, scope, rec.created_at_ms, rec.seq);
                        wb.put_typed(Partition::GameLog, pk, &rec)?;
                        if scope == owner {
                            if let Some(cached) = cache.get_mut(&ts) {
                                if let Some(slot) = cached.iter_mut().find(|r| r.seq == rec.seq) {
                                    slot.video_name = entry.video_name.clone();
                                }
                            }
                        }
                        video_names_updated = video_names_updated.saturating_add(1);
                    }
                }
            }
        }

        let mut seen_rl = HashSet::<(String, String)>::new();
        for entry in &batch.resource_loads {
            let key = (entry.created_at.clone(), entry.resource_url.clone());
            if !seen_rl.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_resource_load(global_existing, &entry.created_at, &entry.resource_url) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::ResourceLoad,
                &entry.created_at,
            );
            rec.resource_url = entry.resource_url.clone();
            rec.resource_type = entry.resource_type.clone();
            rec.location = entry.location.clone();
            populate_world_id(&mut rec);
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        let mut seen_ev = HashSet::<(String, String)>::new();
        for entry in &batch.events {
            let key = (entry.created_at.clone(), entry.data.clone());
            if !seen_ev.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_event(global_existing, &entry.created_at, &entry.data) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::Event,
                &entry.created_at,
            );
            rec.data = entry.data.clone();
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        let mut seen_ex = HashSet::<(String, String)>::new();
        for entry in &batch.externals {
            let key = (entry.created_at.clone(), entry.message.clone());
            if !seen_ex.insert(key) {
                continue;
            }
            let ts = parse_iso_to_ms(&entry.created_at);
            let global_existing =
                load_global_existing_cache(store, &all_owners, ts, &mut global_cache)?;
            if dedup_external(global_existing, &entry.created_at, &entry.message) {
                continue;
            }
            let existing = load_existing_cache(store, &owner, ts, &mut cache)?;
            let mut rec = build_record_from_fields(
                store.next_live_seq()?,
                GameLogKind::External,
                &entry.created_at,
            );
            rec.message = entry.message.clone();
            rec.display_name = entry.display_name.clone();
            rec.user_id = entry.user_id.clone();
            rec.location = entry.location.clone();
            populate_world_id(&mut rec);
            repo.write_to_batch(&mut wb, &owner, &rec)?;
            existing.push(rec);
            inserted = inserted.saturating_add(1);
        }

        if let Some(checkpoint) = &batch.replay_checkpoint {
            let key = crate::config::resolve_config_key("gameLogReplayCheckpoint");
            wb.put_typed(Partition::Config, key.as_bytes(), checkpoint)?;
        }

        wb.commit()?;
        Ok(GameLogWriteCount {
            inserted,
            location_times_updated,
            video_names_updated,
        })
    })
}

fn update_location_time_in_batch(
    store: &FjallStore,
    wb: &mut WriteBatch<'_>,
    owner: &str,
    created_at: &str,
    time: i64,
    cache: &mut std::collections::HashMap<u64, Vec<GameLogRecord>>,
) -> Result<u64, Error> {
    let ts = parse_iso_to_ms(created_at);
    let mut updated = 0_u64;
    for scope in query_owners(owner) {
        let rows = if scope == owner {
            load_existing_cache(store, scope, ts, cache)?.clone()
        } else {
            records_at_ts(store, scope, ts)?
        };
        for mut rec in rows {
            if rec.effective_kind() == GameLogKind::Location && rec.created_at == created_at {
                rec.time_ms = time;
                let pk = tagged_ts_key(tags::PRIMARY, scope, rec.created_at_ms, rec.seq);
                wb.put_typed(Partition::GameLog, pk, &rec)?;
                if scope == owner {
                    if let Some(cached) = cache.get_mut(&ts) {
                        if let Some(slot) = cached.iter_mut().find(|r| r.seq == rec.seq) {
                            slot.time_ms = time;
                        }
                    }
                }
                updated = updated.saturating_add(1);
            }
        }
    }
    Ok(updated)
}

pub fn fill_location_group_name(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    created_at: &str,
    location: &str,
    group_name: &str,
) -> Result<u64, Error> {
    if created_at.trim().is_empty() || location.trim().is_empty() || group_name.trim().is_empty() {
        return Ok(0);
    }
    let owner = canonical_owner(owner_user_id);
    let ts = parse_iso_to_ms(created_at);
    db.with_store(|store| {
        let mut wb = store.batch();
        let mut updated = 0_u64;
        for scope in query_owners(&owner) {
            for mut rec in records_at_ts(store, scope, ts)? {
                if rec.effective_kind() == GameLogKind::Location
                    && rec.created_at == created_at
                    && rec.location == location
                    && rec.group_name.is_empty()
                {
                    rec.group_name = group_name.to_owned();
                    let pk = tagged_ts_key(tags::PRIMARY, scope, rec.created_at_ms, rec.seq);
                    wb.put_typed(Partition::GameLog, pk, &rec)?;
                    updated = updated.saturating_add(1);
                }
            }
        }
        if updated > 0 {
            wb.commit()?;
        }
        Ok(updated)
    })
}

pub(crate) fn insert_game_log_location(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &GameLogLocationEntry,
) -> Result<u64, Error> {
    if entry.location.trim().is_empty() {
        return Ok(0);
    }
    let ts = parse_iso_to_ms(&entry.created_at);
    let existing = records_at_ts(store, owner, ts)?;
    if dedup_location(&existing, &entry.created_at, &entry.location) {
        return Ok(0);
    }
    let mut rec = build_record_from_fields(
        store.next_live_seq()?,
        GameLogKind::Location,
        &entry.created_at,
    );
    rec.location = entry.location.clone();
    rec.world_id = entry.world_id.clone();
    rec.world_name = entry.world_name.clone();
    rec.time_ms = entry.time;
    rec.group_name = entry.group_name.clone();
    populate_world_id(&mut rec);
    GameLogRepo::new(store).write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

pub(crate) fn update_game_log_location_time(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    update: &GameLogLocationTimeUpdate,
) -> Result<u64, Error> {
    if update.created_at.trim().is_empty() || update.time < 0 {
        return Ok(0);
    }
    let mut cache = std::collections::HashMap::new();
    update_location_time_in_batch(
        store,
        batch,
        owner,
        &update.created_at,
        update.time,
        &mut cache,
    )
}

#[cfg(test)]
mod tests;
