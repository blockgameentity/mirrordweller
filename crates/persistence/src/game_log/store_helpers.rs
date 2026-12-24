use std::collections::HashSet;

use vrcx_0_store_fjall::keys::{
    decode_ts_key_tail, normalize_owner, parse_iso_to_ms, secondary_ts_key, secondary_ts_prefix,
    tagged_ts_key, tagged_ts_prefix, tagged_ts_range, tags, world_id_from_location,
};
use vrcx_0_store_fjall::repos::game_log::ROLLUP_TAG_LEAVE;
use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord};
use vrcx_0_store_fjall::{FjallStore, Partition, WriteBatch};

use crate::common::normalize_text;
use crate::ownership::OwnerId;
use crate::Error;

pub(crate) fn canonical_owner(owner_user_id: &OwnerId) -> String {
    normalize_text(owner_user_id.as_str())
}

/// Returns the owner scopes to scan for SQLite `owner_id IN (0, @ownerId)` semantics.
pub(crate) fn query_owners(owner: &str) -> Vec<&str> {
    let trimmed = owner.trim();
    if trimmed.is_empty() {
        vec![""]
    } else {
        vec![trimmed, ""]
    }
}

/// Maps a Fjall `u64` sequence to a strictly positive `i64` row ID while keeping
/// live (`1 << 63`) and migrated (`< 0x4000 << 48`) sequences disjoint.
pub(crate) fn seq_to_row_id(seq: u64) -> i64 {
    if seq == 0 {
        return 0;
    }
    if seq & (1u64 << 63) != 0 {
        ((0x4000_u64 << 48) | (seq & 0x0000_FFFF_FFFF_FFFF)) as i64
    } else {
        (seq & (i64::MAX as u64)) as i64
    }
}

/// Recovers the Fjall `u64` sequence from an `i64` row ID created by [`seq_to_row_id`].
pub(crate) fn row_id_to_seq(row_id: i64) -> Option<u64> {
    if row_id <= 0 {
        return None;
    }
    let raw = row_id as u64;
    if raw & (0x4000_u64 << 48) != 0 {
        Some((0x8000_u64 << 48) | (raw & 0x0000_FFFF_FFFF_FFFF))
    } else {
        Some(raw)
    }
}

/// Removes a GameLog record and all of its secondary indexes (plus any leave rollup).
pub(crate) fn remove_record_in_batch(
    batch: &mut WriteBatch<'_>,
    owner: &str,
    record: &GameLogRecord,
) -> Result<(), Error> {
    let kind = record.effective_kind();
    let ts = record.created_at_ms;
    let seq = record.seq;
    batch.delete(
        Partition::GameLog,
        tagged_ts_key(tags::PRIMARY, owner, ts, seq),
    )?;
    batch.delete(
        Partition::GameLog,
        secondary_ts_key(tags::IDX_KIND, owner, kind.as_str(), ts, seq),
    )?;
    if !record.location.trim().is_empty() {
        batch.delete(
            Partition::GameLog,
            secondary_ts_key(tags::IDX_LOCATION, owner, &record.location, ts, seq),
        )?;
    }
    let wid = record.effective_world_id();
    if !wid.is_empty() {
        batch.delete(
            Partition::GameLog,
            secondary_ts_key(tags::IDX_WORLD, owner, wid, ts, seq),
        )?;
    }
    if !record.user_id.trim().is_empty() {
        batch.delete(
            Partition::GameLog,
            secondary_ts_key(tags::IDX_USER, owner, &record.user_id, ts, seq),
        )?;
    }
    if kind == GameLogKind::JoinLeave && record.event_type == "OnPlayerLeft" {
        batch.delete(
            Partition::Rollups,
            tagged_ts_key(ROLLUP_TAG_LEAVE, owner, ts, seq),
        )?;
    }
    Ok(())
}

pub(crate) fn records_at_ts(
    store: &FjallStore,
    owner: &str,
    ts_ms: u64,
) -> Result<Vec<GameLogRecord>, Error> {
    let range = tagged_ts_range(tags::PRIMARY, owner, Some(ts_ms), Some(ts_ms));
    let rows = store.scan_range_typed::<GameLogRecord, _, _>(Partition::GameLog, range, None)?;
    Ok(rows.into_iter().map(|(_, rec)| rec).collect())
}

pub(crate) fn scan_kind(
    store: &FjallStore,
    owners: &[&str],
    kind: GameLogKind,
    limit: Option<usize>,
) -> Result<Vec<(String, GameLogRecord)>, Error> {
    let mut out = Vec::new();
    for owner in owners {
        let prefix = secondary_ts_prefix(tags::IDX_KIND, owner, kind.as_str());
        for (k, _) in store.scan_prefix_limit_raw(Partition::GameLog, prefix, limit)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                out.push((normalize_owner(owner).to_owned(), rec));
            }
        }
    }
    Ok(out)
}

pub(crate) fn scan_location(
    store: &FjallStore,
    owners: &[&str],
    location: &str,
    kind_filter: Option<GameLogKind>,
) -> Result<Vec<(String, GameLogRecord)>, Error> {
    let mut out = Vec::new();
    for owner in owners {
        let prefix = secondary_ts_prefix(tags::IDX_LOCATION, owner, location);
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, prefix)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                if kind_filter.is_none_or(|k| rec.effective_kind() == k) {
                    out.push((normalize_owner(owner).to_owned(), rec));
                }
            }
        }
    }
    Ok(out)
}

pub(crate) fn scan_world(
    store: &FjallStore,
    owners: &[&str],
    world_id: &str,
    kind_filter: Option<GameLogKind>,
) -> Result<Vec<(String, GameLogRecord)>, Error> {
    let mut out = Vec::new();
    for owner in owners {
        let prefix = secondary_ts_prefix(tags::IDX_WORLD, owner, world_id);
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, prefix)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                if kind_filter.is_none_or(|k| rec.effective_kind() == k) {
                    out.push((normalize_owner(owner).to_owned(), rec));
                }
            }
        }
    }
    Ok(out)
}

pub(crate) fn scan_user(
    store: &FjallStore,
    owners: &[&str],
    user_id: &str,
    kind_filter: Option<GameLogKind>,
) -> Result<Vec<(String, GameLogRecord)>, Error> {
    let mut out = Vec::new();
    for owner in owners {
        let prefix = secondary_ts_prefix(tags::IDX_USER, owner, user_id);
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, prefix)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                if kind_filter.is_none_or(|k| rec.effective_kind() == k) {
                    out.push((normalize_owner(owner).to_owned(), rec));
                }
            }
        }
    }
    Ok(out)
}

pub(crate) fn scan_all_primary_owners(store: &FjallStore) -> Result<Vec<String>, Error> {
    let mut owners = HashSet::new();
    let prefix = [tags::PRIMARY, 0u8];
    for (k, _) in store.scan_prefix_raw(Partition::GameLog, prefix)? {
        if let Some(rest) = k.strip_prefix(&prefix) {
            if let Some(pos) = rest.iter().position(|&b| b == 0u8) {
                if let Ok(owner) = std::str::from_utf8(&rest[..pos]) {
                    owners.insert(owner.to_owned());
                }
            }
        }
    }
    let mut list: Vec<String> = owners.into_iter().collect();
    list.sort();
    Ok(list)
}

pub(crate) fn scan_all_primary(
    store: &FjallStore,
    owners: &[&str],
) -> Result<Vec<(String, GameLogRecord)>, Error> {
    let mut out = Vec::new();
    for owner in owners {
        let prefix = tagged_ts_prefix(tags::PRIMARY, owner);
        for (_, rec) in store.scan_prefix_typed::<GameLogRecord>(Partition::GameLog, prefix)? {
            out.push((normalize_owner(owner).to_owned(), rec));
        }
    }
    Ok(out)
}

pub(crate) fn build_record_from_fields(
    seq: u64,
    kind: GameLogKind,
    created_at: &str,
) -> GameLogRecord {
    GameLogRecord {
        seq,
        kind: Some(kind),
        created_at: created_at.to_owned(),
        created_at_ms: parse_iso_to_ms(created_at),
        ..GameLogRecord::default()
    }
}

pub(crate) fn populate_world_id(rec: &mut GameLogRecord) {
    if rec.world_id.is_empty() && !rec.location.is_empty() {
        rec.world_id = world_id_from_location(&rec.location).to_owned();
    }
}

pub(crate) fn record_sort_desc(a: &GameLogRecord, b: &GameLogRecord) -> std::cmp::Ordering {
    b.created_at
        .cmp(&a.created_at)
        .then_with(|| seq_to_row_id(b.seq).cmp(&seq_to_row_id(a.seq)))
}

pub(crate) fn record_sort_id_desc(a: &GameLogRecord, b: &GameLogRecord) -> std::cmp::Ordering {
    seq_to_row_id(b.seq).cmp(&seq_to_row_id(a.seq))
}

pub(crate) fn record_sort_id_asc(a: &GameLogRecord, b: &GameLogRecord) -> std::cmp::Ordering {
    seq_to_row_id(a.seq).cmp(&seq_to_row_id(b.seq))
}

pub(crate) fn record_sort_created_asc(a: &GameLogRecord, b: &GameLogRecord) -> std::cmp::Ordering {
    a.created_at
        .cmp(&b.created_at)
        .then_with(|| seq_to_row_id(a.seq).cmp(&seq_to_row_id(b.seq)))
}
