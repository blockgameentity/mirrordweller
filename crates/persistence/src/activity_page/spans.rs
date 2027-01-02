use std::collections::HashMap;

use vrcx_0_contracts::activity_page::ActivityLocationSpan as LocationSpan;
use vrcx_0_core::activity_sessions::{span_duration_ms, SpanEnd};
use vrcx_0_store_fjall::keys::{decode_ts_key_tail, secondary_ts_prefix, tagged_ts_key, tags};
use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord};
use vrcx_0_store_fjall::{FjallStore, Partition};

use crate::activity::{activity_iso_from_ms, parse_activity_time_ms};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

pub(super) struct SourceRow {
    pub(super) left_at: String,
    pub(super) time: i64,
    pub(super) location: String,
    pub(super) world_id: String,
    pub(super) world_name: String,
    pub(super) access_bucket: String,
}

pub(super) struct UnclosedStay {
    pub(super) started_at: String,
    pub(super) last_at: String,
    pub(super) location: String,
    pub(super) world_name: String,
}

fn owners_for(owner_user_id: &OwnerId) -> Vec<&str> {
    let owner = owner_user_id.as_str().trim();
    if owner.is_empty() {
        vec![""]
    } else {
        vec![owner, ""]
    }
}

fn classify_access_bucket(location: &str) -> String {
    if location.contains("~private(") && location.contains("~canRequestInvite") {
        "invitePlus".into()
    } else if location.contains("~private(") {
        "invite".into()
    } else if location.contains("~friends(") {
        "friends".into()
    } else if location.contains("~hidden(") {
        "friendsPlus".into()
    } else if location.contains("~group(") {
        "group".into()
    } else if location.starts_with("wrld_") && location.contains(':') {
        "public".into()
    } else {
        "unknown".into()
    }
}

fn world_id_from_location(location: &str) -> String {
    if location.starts_with("wrld_") {
        location.split(':').next().unwrap_or(location).to_owned()
    } else {
        String::new()
    }
}

fn load_kind(
    store: &FjallStore,
    owners: &[&str],
    kind: GameLogKind,
) -> Result<Vec<GameLogRecord>, Error> {
    let mut out = Vec::new();
    for scope in owners {
        let pfx = secondary_ts_prefix(tags::IDX_KIND, scope, kind.as_str());
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                out.push(rec);
            }
        }
    }
    Ok(out)
}

pub fn read_instance_spans(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: Option<i64>,
    to_ms: i64,
) -> Result<Vec<LocationSpan>, Error> {
    let rows = read_source_rows(db, owner_user_id, from_ms, to_ms)?;
    Ok(clip_spans(&spans_from_rows(&rows), from_ms, to_ms))
}

pub fn read_play_spans(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: Option<i64>,
    to_ms: i64,
    open_location: Option<&str>,
) -> Result<Vec<LocationSpan>, Error> {
    let mut spans = spans_from_rows(&read_source_rows(db, owner_user_id, from_ms, to_ms)?);
    let open = match open_location {
        Some(location) => read_open_instance_span(db, owner_user_id, location, to_ms)?,
        None => None,
    };
    if let Some(open) = open {
        spans.retain(|span| span.start_ms != open.start_ms);
        spans.push(open);
    }
    Ok(clip_spans(&spans, from_ms, to_ms))
}

fn read_open_instance_span(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    location: &str,
    now_ms: i64,
) -> Result<Option<LocationSpan>, Error> {
    let location = location.trim();
    if location.is_empty() {
        return Ok(None);
    }
    let owners = owners_for(owner_user_id);
    db.with_store(|store| {
        let mut matches: Vec<_> = load_kind(store, &owners, GameLogKind::Location)?
            .into_iter()
            .filter(|r| r.location == location)
            .collect();
        matches.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.seq.cmp(&a.seq))
        });
        let Some(rec) = matches.first() else {
            return Ok(None);
        };
        if rec.time_ms != 0 {
            return Ok(None);
        }
        let Some(start_ms) = parse_activity_time_ms(&rec.created_at) else {
            return Ok(None);
        };
        let duration_ms = span_duration_ms(start_ms, 0, SpanEnd::OpenTail, now_ms);
        if duration_ms <= 0 {
            return Ok(None);
        }
        Ok(Some(LocationSpan {
            start_ms,
            end_ms: start_ms + duration_ms,
            world_id: world_id_from_location(&rec.location),
            world_name: rec.world_name.clone(),
            access_bucket: classify_access_bucket(&rec.location),
        }))
    })
}

const UNCLOSED_STAY_LOOKBACK_MS: i64 = 7 * 24 * 60 * 60 * 1_000;

fn merge_intervals(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    if intervals.len() <= 1 {
        return intervals;
    }
    intervals.sort_unstable_by_key(|&(start, _)| start);
    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(intervals.len());
    for (start, end) in intervals {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                if end > last.1 {
                    last.1 = end;
                }
                continue;
            }
        }
        merged.push((start, end));
    }
    merged
}

fn overlaps_any(merged: &[(i64, i64)], start_ms: i64, end_ms: i64) -> bool {
    let idx = merged.partition_point(|&(_, closed_end)| closed_end <= start_ms);
    merged
        .get(idx)
        .is_some_and(|&(closed_start, _)| closed_start < end_ms)
}

pub(super) fn read_source_rows(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: Option<i64>,
    to_ms: i64,
) -> Result<Vec<SourceRow>, Error> {
    let mut rows = read_closed_rows(db, owner_user_id, from_ms, to_ms)?;
    let closed = merge_intervals(rows.iter().filter_map(row_bounds).collect());
    rows.extend(
        read_unclosed_rows(db, owner_user_id, from_ms, to_ms)?
            .into_iter()
            .filter(|row| {
                row_bounds(row).is_some_and(|(start_ms, end_ms)| {
                    from_ms.is_none_or(|from_ms| end_ms > from_ms)
                        && !overlaps_any(&closed, start_ms, end_ms)
                })
            }),
    );
    rows.sort_by_cached_key(|row| parse_activity_time_ms(&row.left_at));
    Ok(rows)
}

fn row_bounds(row: &SourceRow) -> Option<(i64, i64)> {
    let end_ms = parse_activity_time_ms(&row.left_at)?;
    Some((end_ms.checked_sub(row.time)?, end_ms))
}

pub(super) fn read_unclosed_stays(
    store: &FjallStore,
    owners: &[&str],
    user_id: &str,
    from_iso: Option<&str>,
    to_iso: Option<&str>,
) -> Result<Vec<UnclosedStay>, Error> {
    let mut locs = load_kind(store, owners, GameLogKind::Location)?;
    locs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    let join_leave = load_kind(store, owners, GameLogKind::JoinLeave)?;
    let video = load_kind(store, owners, GameLogKind::VideoPlay)?;
    let portal = load_kind(store, owners, GameLogKind::PortalSpawn)?;
    let resource = load_kind(store, owners, GameLogKind::ResourceLoad)?;

    let mut out = Vec::new();
    for (idx, loc) in locs.iter().enumerate() {
        if loc.time_ms != 0 || !loc.location.starts_with("wrld_") {
            continue;
        }
        if from_iso.is_some_and(|f| loc.created_at.as_str() < f) {
            continue;
        }
        if to_iso.is_some_and(|t| loc.created_at.as_str() > t) {
            continue;
        }
        let next_at = locs
            .get(idx + 1)
            .filter(|n| n.created_at > loc.created_at)
            .map(|n| n.created_at.as_str());
        let has_self_leave = join_leave.iter().any(|j| {
            j.event_type == "OnPlayerLeft"
                && j.time_ms > 0
                && j.user_id == user_id
                && j.location == loc.location
                && j.created_at >= loc.created_at
                && next_at.is_none_or(|n| j.created_at.as_str() <= n)
        });
        if has_self_leave {
            continue;
        }
        let mut last_at = String::new();
        for ev in join_leave
            .iter()
            .chain(video.iter())
            .chain(portal.iter())
            .chain(resource.iter())
        {
            if ev.location == loc.location
                && ev.created_at >= loc.created_at
                && next_at.is_none_or(|n| ev.created_at.as_str() < n)
                && ev.created_at > last_at
            {
                last_at = ev.created_at.clone();
            }
        }
        if last_at > loc.created_at {
            out.push(UnclosedStay {
                started_at: loc.created_at.clone(),
                last_at,
                location: loc.location.clone(),
                world_name: loc.world_name.clone(),
            });
        }
    }
    Ok(out)
}

fn read_unclosed_rows(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: Option<i64>,
    to_ms: i64,
) -> Result<Vec<SourceRow>, Error> {
    let owners = owners_for(owner_user_id);
    let to_iso = activity_iso_from_ms(to_ms);
    let from_iso =
        from_ms.map(|f| activity_iso_from_ms(f.saturating_sub(UNCLOSED_STAY_LOOKBACK_MS)));
    db.with_store(|store| {
        let stays = read_unclosed_stays(
            store,
            &owners,
            owner_user_id.as_str(),
            from_iso.as_deref(),
            Some(&to_iso),
        )?;
        Ok(stays
            .into_iter()
            .filter_map(|s| {
                let start_ms = parse_activity_time_ms(&s.started_at)?;
                let time = parse_activity_time_ms(&s.last_at)? - start_ms;
                (time > 0).then(|| SourceRow {
                    left_at: s.last_at,
                    time,
                    world_id: world_id_from_location(&s.location),
                    access_bucket: classify_access_bucket(&s.location),
                    location: s.location,
                    world_name: s.world_name,
                })
            })
            .collect())
    })
}

fn read_closed_rows(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: Option<i64>,
    to_ms: i64,
) -> Result<Vec<SourceRow>, Error> {
    let owners = owners_for(owner_user_id);
    let user_id = owner_user_id.as_str();
    db.with_store(|store| {
        let mut loc_names = HashMap::<String, (u64, String)>::new();
        for loc in load_kind(store, &owners, GameLogKind::Location)? {
            let entry = loc_names.entry(loc.location).or_insert((0, String::new()));
            if loc.seq >= entry.0 {
                *entry = (loc.seq, loc.world_name);
            }
        }
        let mut rows: Vec<_> = load_kind(store, &owners, GameLogKind::JoinLeave)?
            .into_iter()
            .filter(|jl| {
                if jl.user_id != user_id || jl.event_type != "OnPlayerLeft" || jl.time_ms <= 0 {
                    return false;
                }
                let Some(end_ms) = parse_activity_time_ms(&jl.created_at) else {
                    return false;
                };
                if from_ms.is_some_and(|f| end_ms < f) {
                    return false;
                }
                let start_ms = end_ms - jl.time_ms;
                start_ms <= to_ms
            })
            .collect();
        rows.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.seq.cmp(&b.seq))
        });
        Ok(rows
            .into_iter()
            .map(|jl| {
                let world_name = loc_names
                    .get(&jl.location)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default();
                SourceRow {
                    left_at: jl.created_at,
                    time: jl.time_ms,
                    world_id: world_id_from_location(&jl.location),
                    access_bucket: classify_access_bucket(&jl.location),
                    location: jl.location,
                    world_name,
                }
            })
            .collect())
    })
}

fn spans_from_rows(rows: &[SourceRow]) -> Vec<LocationSpan> {
    let mut spans = Vec::with_capacity(rows.len());
    for row in rows {
        if row.time <= 0 {
            continue;
        }
        let Some(end_ms) = parse_activity_time_ms(&row.left_at) else {
            continue;
        };
        let Some(start_ms) = end_ms.checked_sub(row.time) else {
            continue;
        };
        spans.push(LocationSpan {
            start_ms,
            end_ms,
            world_id: row.world_id.clone(),
            world_name: row.world_name.clone(),
            access_bucket: row.access_bucket.clone(),
        });
    }
    spans
}

fn clip_spans(spans: &[LocationSpan], from_ms: Option<i64>, to_ms: i64) -> Vec<LocationSpan> {
    let mut clipped = Vec::with_capacity(spans.len());
    for span in spans {
        let start_ms = match from_ms {
            Some(from_ms) => span.start_ms.max(from_ms),
            None => span.start_ms,
        };
        let end_ms = span.end_ms.min(to_ms);
        if end_ms <= start_ms {
            continue;
        }
        clipped.push(LocationSpan {
            start_ms,
            end_ms,
            world_id: span.world_id.clone(),
            world_name: span.world_name.clone(),
            access_bucket: span.access_bucket.clone(),
        });
    }
    clipped
}
