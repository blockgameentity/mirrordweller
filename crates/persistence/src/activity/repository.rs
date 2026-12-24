use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, Weak},
};

use chrono::{DateTime, NaiveDateTime, SecondsFormat, Utc};
use serde_json::{json, Value};
use vrcx_0_core::activity_sessions::{
    merge_sessions_with_gap, span_duration_ms, ActivitySession, SpanEnd, PLAY_SESSION_MERGE_GAP_MS,
};
use vrcx_0_store_fjall::keys::{
    decode_ts_key_tail, secondary_ts_prefix, tagged_entity_key, tagged_entity_prefix,
    tagged_ts_key, tagged_ts_prefix, tags,
};
use vrcx_0_store_fjall::repos::{
    ActivityBucketCacheRecord, ActivityRepo, ActivitySessionRecord, ActivitySyncStateRecord,
    FeedKind, FeedQuery, FeedRepo, GameLogKind, GameLogRecord,
};
use vrcx_0_store_fjall::{FjallStore, Partition, WriteBatch};

use crate::common::{normalize_text, value_as_i64};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

use super::types::*;

const TAG_SYNC_STATE: u8 = b's';
const TAG_SESSION: u8 = b'e';
const TAG_BUCKET_CACHE: u8 = b'b';

struct ActivitySourceLocationRow {
    created_at: String,
    time: i64,
}

type ActivityRefreshLockMap = HashMap<(PathBuf, String), Weak<Mutex<()>>>;

fn with_activity_refresh_lock<T>(
    db: &DatabaseService,
    user_id: &str,
    operation: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    static LOCKS: OnceLock<Mutex<ActivityRefreshLockMap>> = OnceLock::new();
    let key = (db.db_path().to_path_buf(), user_id.to_string());
    let lock = {
        let mut locks = LOCKS
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        locks.retain(|_, lock| lock.strong_count() > 0);
        locks.get(&key).and_then(Weak::upgrade).unwrap_or_else(|| {
            let lock = Arc::new(Mutex::new(()));
            locks.insert(key, Arc::downgrade(&lock));
            lock
        })
    };
    let _guard = lock.lock().unwrap_or_else(|error| error.into_inner());
    operation()
}

fn activity_now_ms(input: Option<i64>) -> i64 {
    input.unwrap_or_else(|| Utc::now().timestamp_millis())
}

pub(crate) fn activity_iso_from_ms(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(Utc::now)
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub(crate) fn parse_activity_time_ms(value: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(value)
        .map(|value| value.timestamp_millis())
        .ok()
        .or_else(|| {
            NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S")
                .ok()
                .map(|value| value.and_utc().timestamp_millis())
        })
}

fn clamp_activity_range_days(value: &Value, default_value: i64) -> i64 {
    let days = value_as_i64(value);
    let days = if days > 0 { days } else { default_value };
    days.clamp(1, ACTIVITY_MAX_RANGE_DAYS)
}

fn activity_session_output_from_data(session: &ActivitySession) -> ActivitySessionOutput {
    ActivitySessionOutput {
        start: session.start,
        end: session.end,
        is_open_tail: session.is_open_tail,
        source_revision: session.source_revision.clone(),
    }
}

fn activity_session_input_from_data(session: &ActivitySession) -> ActivitySessionInput {
    ActivitySessionInput {
        start: json!(session.start),
        end: json!(session.end),
        is_open_tail: session.is_open_tail,
        source_revision: session.source_revision.clone(),
    }
}

fn sync_record_to_output(rec: ActivitySyncStateRecord) -> ActivitySyncStateOutput {
    ActivitySyncStateOutput {
        user_id: rec.user_id,
        updated_at: rec.updated_at,
        is_self: rec.is_self,
        source_last_created_at: rec.source_last_created_at,
        pending_session_start_at: match rec.pending_session_start_at {
            Some(v) => json!(v),
            None => Value::Null,
        },
        cached_range_days: rec.cached_range_days,
    }
}

fn sync_output_to_record(user_id: &str, sync: &ActivitySyncStateOutput) -> ActivitySyncStateRecord {
    ActivitySyncStateRecord {
        user_id: user_id.to_owned(),
        updated_at: sync.updated_at.clone(),
        is_self: sync.is_self,
        source_last_created_at: sync.source_last_created_at.clone(),
        pending_session_start_at: match &sync.pending_session_start_at {
            Value::Null => None,
            other => Some(value_as_i64(other)),
        },
        cached_range_days: sync.cached_range_days,
    }
}

fn scan_gamelog_locations(
    store: &FjallStore,
    owner: &str,
) -> Result<Vec<ActivitySourceLocationRow>, Error> {
    let owners: Vec<&str> = if owner.trim().is_empty() {
        vec![""]
    } else {
        vec![owner.trim(), ""]
    };
    let mut rows = Vec::new();
    for scope in owners {
        let pfx = secondary_ts_prefix(tags::IDX_KIND, scope, GameLogKind::Location.as_str());
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                rows.push(ActivitySourceLocationRow {
                    created_at: rec.created_at,
                    time: rec.time_ms,
                });
            }
        }
    }
    rows.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(rows)
}

fn read_activity_sessions_data(
    store: &FjallStore,
    owner: &str,
    user_id: &str,
) -> Result<Vec<ActivitySession>, Error> {
    let mut rows = ActivityRepo::new(store).list_sessions(owner, user_id, None, None)?;
    rows.sort_by_key(|r| r.start_at);
    Ok(rows
        .into_iter()
        .map(|r| ActivitySession {
            start: r.start_at,
            end: r.end_at,
            is_open_tail: r.is_open_tail,
            source_revision: r.source_revision,
        })
        .collect())
}

fn read_activity_sync_state(
    store: &FjallStore,
    owner: &str,
    user_id: &str,
) -> Result<Option<ActivitySyncStateOutput>, Error> {
    Ok(ActivityRepo::new(store)
        .get_sync_state(owner, user_id)?
        .map(sync_record_to_output))
}

fn default_activity_sync_state(user_id: &str) -> ActivitySyncStateOutput {
    ActivitySyncStateOutput {
        user_id: user_id.to_string(),
        updated_at: String::new(),
        is_self: true,
        source_last_created_at: String::new(),
        pending_session_start_at: Value::Null,
        cached_range_days: 0,
    }
}

fn read_self_activity_source_slice(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_date: &str,
    to_date: &str,
) -> Result<Vec<ActivitySourceLocationRow>, Error> {
    db.with_store(|store| {
        let all = scan_gamelog_locations(store, owner_user_id.as_str())?;
        let mut out = Vec::new();
        if let Some(prev) = all
            .iter()
            .filter(|r| r.created_at.as_str() < from_date)
            .last()
        {
            out.push(ActivitySourceLocationRow {
                created_at: prev.created_at.clone(),
                time: prev.time,
            });
        }
        for r in &all {
            if r.created_at.as_str() >= from_date
                && (to_date.is_empty() || r.created_at.as_str() < to_date)
            {
                out.push(ActivitySourceLocationRow {
                    created_at: r.created_at.clone(),
                    time: r.time,
                });
            }
        }
        if !to_date.is_empty() {
            if let Some(next) = all.iter().find(|r| r.created_at.as_str() >= to_date) {
                out.push(ActivitySourceLocationRow {
                    created_at: next.created_at.clone(),
                    time: next.time,
                });
            }
        }
        Ok(out)
    })
}

fn read_self_activity_source_after(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    after_created_at: &str,
    inclusive: bool,
) -> Result<Vec<ActivitySourceLocationRow>, Error> {
    let after = normalize_text(after_created_at);
    db.with_store(|store| {
        let all = scan_gamelog_locations(store, owner_user_id.as_str())?;
        Ok(all
            .into_iter()
            .filter(|r| {
                if inclusive {
                    r.created_at >= after
                } else {
                    r.created_at > after
                }
            })
            .collect())
    })
}

fn build_sessions_from_gamelog(
    rows: &[ActivitySourceLocationRow],
    now_ms: i64,
    may_have_open_tail: bool,
    source_revision: &str,
) -> Vec<ActivitySession> {
    let mut raw_sessions = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let Some(start) = parse_activity_time_ms(&row.created_at) else {
            continue;
        };
        let end = match rows.get(index + 1) {
            Some(next) => match parse_activity_time_ms(&next.created_at) {
                Some(next_start) => SpanEnd::NextStart(next_start),
                None => SpanEnd::UnknownNextStart,
            },
            None => SpanEnd::OpenTail,
        };
        let duration = span_duration_ms(start, row.time, end, now_ms);
        if duration > 0 {
            raw_sessions.push(ActivitySession {
                start,
                end: start + duration,
                is_open_tail: false,
                source_revision: source_revision.to_string(),
            });
        }
    }

    let mut sessions = merge_sessions_with_gap(&[], &raw_sessions, PLAY_SESSION_MERGE_GAP_MS);
    if may_have_open_tail {
        if let Some(last) = sessions.last_mut() {
            last.is_open_tail = true;
        }
    }
    sessions
}

fn write_activity_snapshot(
    store: &FjallStore,
    owner: &str,
    user_id: &str,
    sync: &ActivitySyncStateOutput,
    sessions: &[ActivitySession],
    replace_from_start_at: Option<i64>,
) -> Result<(), Error> {
    let session_inputs: Vec<ActivitySessionInput> = sessions
        .iter()
        .map(activity_session_input_from_data)
        .collect();
    let mut wb = store.batch();
    let sync_rec = sync_output_to_record(user_id, sync);
    wb.put_typed(
        Partition::Activity,
        tagged_entity_key(TAG_SYNC_STATE, owner, user_id),
        &sync_rec,
    )?;
    delete_sessions_in_batch(store, &mut wb, owner, user_id, replace_from_start_at)?;
    insert_activity_sessions_in_batch(&mut wb, owner, user_id, &session_inputs)?;
    wb.commit()?;
    Ok(())
}

fn delete_sessions_in_batch(
    store: &FjallStore,
    wb: &mut WriteBatch<'_>,
    owner: &str,
    user_id: &str,
    from_start_at: Option<i64>,
) -> Result<(), Error> {
    for (k, rec) in store.scan_prefix_typed::<ActivitySessionRecord>(
        Partition::Activity,
        tagged_ts_prefix(TAG_SESSION, owner),
    )? {
        if rec.user_id == user_id && from_start_at.is_none_or(|min| rec.start_at >= min) {
            wb.delete(Partition::Activity, k)?;
        }
    }
    Ok(())
}

fn insert_activity_sessions_in_batch(
    wb: &mut WriteBatch<'_>,
    owner: &str,
    user_id: &str,
    sessions: &[ActivitySessionInput],
) -> Result<(), Error> {
    for session in sessions {
        let start_at = value_as_i64(&session.start);
        let session_id = start_at.max(0) as u64;
        let rec = ActivitySessionRecord {
            session_id,
            user_id: user_id.to_owned(),
            start_at,
            end_at: value_as_i64(&session.end),
            is_open_tail: session.is_open_tail,
            source_revision: session.source_revision.clone(),
        };
        let key = tagged_ts_key(TAG_SESSION, owner, session_id, session_id);
        wb.put_typed(Partition::Activity, key, &rec)?;
    }
    Ok(())
}

fn activity_refresh_output(
    sync: ActivitySyncStateOutput,
    sessions: Vec<ActivitySession>,
    source_count: usize,
) -> ActivitySelfSessionsRefreshOutput {
    ActivitySelfSessionsRefreshOutput {
        sync,
        sessions: sessions
            .iter()
            .map(activity_session_output_from_data)
            .collect(),
        source_count,
    }
}

pub fn activity_friend_presence_slice(
    db: &DatabaseService,
    query: ActivityFriendPresenceSliceInput,
) -> Result<Vec<ActivityPresenceOutput>, Error> {
    let owner = normalize_text(query.owner_user_id.as_str());
    let user_id = normalize_text(query.user_id);
    if owner.is_empty() || user_id.is_empty() {
        return Ok(Vec::new());
    }
    let from_date = normalize_text(query.from_date_iso);
    let to_date = normalize_text(query.to_date_iso);
    db.with_store(|store| {
        let page = FeedRepo::new(store).query(
            &owner,
            &FeedQuery {
                kinds: vec![FeedKind::OnlineOffline],
                user_id: Some(user_id),
                limit: usize::MAX,
                ..FeedQuery::default()
            },
        )?;
        let mut all: Vec<_> = page
            .items
            .into_iter()
            .filter(|r| r.event_type == "Online" || r.event_type == "Offline")
            .collect();
        all.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        let mut out = Vec::new();
        if let Some(prev) = all.iter().filter(|r| r.created_at < from_date).last() {
            out.push(ActivityPresenceOutput {
                created_at: prev.created_at.clone(),
                r#type: prev.event_type.clone(),
            });
        }
        for r in &all {
            if r.created_at >= from_date && (to_date.is_empty() || r.created_at < to_date) {
                out.push(ActivityPresenceOutput {
                    created_at: r.created_at.clone(),
                    r#type: r.event_type.clone(),
                });
            }
        }
        if !to_date.is_empty() {
            if let Some(next) = all.iter().find(|r| r.created_at >= to_date) {
                out.push(ActivityPresenceOutput {
                    created_at: next.created_at.clone(),
                    r#type: next.event_type.clone(),
                });
            }
        }
        out.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(out)
    })
}

fn activity_friend_presence_bound(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
    want_max: bool,
) -> Result<String, Error> {
    let owner = normalize_text(owner_user_id.as_str());
    let user_id = normalize_text(user_id);
    if owner.is_empty() || user_id.is_empty() {
        return Ok(String::new());
    }
    db.with_store(|store| {
        let page = FeedRepo::new(store).query(
            &owner,
            &FeedQuery {
                kinds: vec![FeedKind::OnlineOffline],
                user_id: Some(user_id),
                limit: usize::MAX,
                ..FeedQuery::default()
            },
        )?;
        let iter = page
            .items
            .into_iter()
            .filter(|r| r.event_type == "Online" || r.event_type == "Offline")
            .map(|r| r.created_at);
        let picked = if want_max { iter.max() } else { iter.min() };
        Ok(picked.unwrap_or_default())
    })
}

pub fn activity_friend_presence_first_created_at(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
) -> Result<String, Error> {
    activity_friend_presence_bound(db, owner_user_id, user_id, false)
}

pub fn activity_friend_presence_last_created_at(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: &str,
) -> Result<String, Error> {
    activity_friend_presence_bound(db, owner_user_id, user_id, true)
}

pub(super) fn activity_self_source_first_created_at(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<String, Error> {
    db.with_store(|store| {
        Ok(scan_gamelog_locations(store, owner_user_id.as_str())?
            .first()
            .map(|r| r.created_at.clone())
            .unwrap_or_default())
    })
}

pub fn activity_self_source_bounds(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<ActivitySelfSourceBoundsOutput, Error> {
    db.with_store(|store| {
        let rows = scan_gamelog_locations(store, owner_user_id.as_str())?;
        Ok(ActivitySelfSourceBoundsOutput {
            first_created_at: rows
                .first()
                .map(|r| r.created_at.clone())
                .unwrap_or_default(),
            last_created_at: rows
                .last()
                .map(|r| r.created_at.clone())
                .unwrap_or_default(),
            count: rows.len() as i64,
        })
    })
}

pub fn activity_self_sessions_refresh(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    mut input: ActivitySelfSessionsRefreshInput,
) -> Result<ActivitySelfSessionsRefreshOutput, Error> {
    let user_id = normalize_text(owner_user_id.as_str());
    if user_id.is_empty() {
        return Err(Error::Custom(
            "ActivitySelfSessionsRefresh requires userId.".into(),
        ));
    }
    input.user_id = user_id.clone();
    with_activity_refresh_lock(db, &user_id, || {
        activity_self_sessions_refresh_inner(db, input, OwnerId::new(user_id.clone()))
    })
}

pub fn activity_self_caches_invalidate(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<(), Error> {
    let user_id = normalize_text(owner_user_id.as_str());
    if user_id.is_empty() {
        return Ok(());
    }
    with_activity_refresh_lock(db, &user_id, || {
        db.with_store(|store| {
            let mut wb = store.batch();
            wb.delete(
                Partition::Activity,
                tagged_entity_key(TAG_SYNC_STATE, &user_id, &user_id),
            )?;
            for (k, rec) in store.scan_prefix_typed::<ActivityBucketCacheRecord>(
                Partition::Activity,
                tagged_entity_prefix(TAG_BUCKET_CACHE, &user_id),
            )? {
                if rec.user_id == user_id {
                    wb.delete(Partition::Activity, k)?;
                }
            }
            wb.commit()?;
            Ok(())
        })
    })
}

pub(super) fn activity_self_sessions_refresh_auto(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    range_days: i64,
    now_ms: Option<i64>,
    force_refresh: bool,
) -> Result<ActivitySelfSessionsRefreshOutput, Error> {
    let user_id = normalize_text(owner_user_id.as_str());
    if user_id.is_empty() {
        return Err(Error::Custom(
            "ActivitySelfSessionsRefresh requires userId.".into(),
        ));
    }
    with_activity_refresh_lock(db, &user_id, || {
        let sync_state = activity_sync_state_get(db, user_id.clone())?;
        let range_days = if force_refresh {
            sync_state
                .as_ref()
                .map(|sync| sync.cached_range_days.max(range_days))
                .unwrap_or(range_days)
        } else {
            range_days
        };
        let mode = if force_refresh
            || sync_state
                .as_ref()
                .is_none_or(|sync| sync.source_last_created_at.is_empty())
        {
            ActivityRefreshMode::Full
        } else if sync_state
            .as_ref()
            .is_some_and(|sync| sync.cached_range_days < range_days)
        {
            ActivityRefreshMode::Expand
        } else {
            ActivityRefreshMode::Incremental
        };
        activity_self_sessions_refresh_inner(
            db,
            ActivitySelfSessionsRefreshInput {
                user_id: user_id.clone(),
                mode,
                range_days: json!(range_days),
                now_ms,
            },
            OwnerId::new(user_id.clone()),
        )
    })
}

fn activity_self_sessions_refresh_inner(
    db: &DatabaseService,
    input: ActivitySelfSessionsRefreshInput,
    owner_user_id: OwnerId,
) -> Result<ActivitySelfSessionsRefreshOutput, Error> {
    let user_id = owner_user_id.as_str();
    let now_ms = activity_now_ms(input.now_ms);
    let now_iso = activity_iso_from_ms(now_ms);

    let (mut sync, mut sessions) = db.with_store(|store| {
        let sync = read_activity_sync_state(store, user_id, user_id)?
            .unwrap_or_else(|| default_activity_sync_state(user_id));
        let sessions = read_activity_sessions_data(store, user_id, user_id)?;
        Ok((sync, sessions))
    })?;

    match input.mode {
        ActivityRefreshMode::Full => {
            let range_days =
                clamp_activity_range_days(&input.range_days, ACTIVITY_INITIAL_RANGE_DAYS);
            let from_date = activity_iso_from_ms(now_ms - range_days * ACTIVITY_DAY_MS);
            let rows = read_self_activity_source_slice(db, &owner_user_id, &from_date, "")?;
            let source_last_created_at = rows
                .last()
                .map(|row| row.created_at.clone())
                .unwrap_or_default();
            sessions = build_sessions_from_gamelog(&rows, now_ms, true, &source_last_created_at);
            sync = ActivitySyncStateOutput {
                user_id: user_id.to_string(),
                updated_at: now_iso,
                is_self: true,
                source_last_created_at,
                pending_session_start_at: Value::Null,
                cached_range_days: range_days,
            };
            db.with_store(|store| {
                write_activity_snapshot(store, user_id, user_id, &sync, &sessions, None)
            })?;
            Ok(activity_refresh_output(sync, sessions, rows.len()))
        }
        ActivityRefreshMode::Incremental => {
            if sync.source_last_created_at.is_empty() {
                return Ok(activity_refresh_output(sync, sessions, 0));
            }
            let rows = read_self_activity_source_after(
                db,
                &owner_user_id,
                &sync.source_last_created_at,
                true,
            )?;
            if rows.is_empty() {
                sync.updated_at = now_iso;
                db.with_store(|store| {
                    ActivityRepo::new(store)
                        .upsert_sync_state(user_id, &sync_output_to_record(user_id, &sync))
                        .map_err(Error::from)
                })?;
                return Ok(activity_refresh_output(sync, sessions, 0));
            }
            let source_last_created_at = rows
                .last()
                .map(|row| row.created_at.clone())
                .unwrap_or_default();
            let computed =
                build_sessions_from_gamelog(&rows, now_ms, true, &source_last_created_at);
            let replace_from_start_at = sessions.last().map(|session| session.start);
            sessions = merge_sessions_with_gap(&sessions, &computed, PLAY_SESSION_MERGE_GAP_MS);
            sync.updated_at = now_iso;
            sync.source_last_created_at = source_last_created_at;
            sync.pending_session_start_at = Value::Null;
            let tail_sessions = match replace_from_start_at {
                Some(replace_from_start_at) => sessions
                    .iter()
                    .filter(|session| session.start >= replace_from_start_at)
                    .cloned()
                    .collect::<Vec<_>>(),
                None => sessions.clone(),
            };
            db.with_store(|store| {
                write_activity_snapshot(
                    store,
                    user_id,
                    user_id,
                    &sync,
                    &tail_sessions,
                    replace_from_start_at,
                )
            })?;
            Ok(activity_refresh_output(sync, sessions, rows.len()))
        }
        ActivityRefreshMode::Expand => {
            let range_days = clamp_activity_range_days(
                &input.range_days,
                (sync.cached_range_days + ACTIVITY_FULL_CACHE_BATCH_DAYS)
                    .max(ACTIVITY_INITIAL_RANGE_DAYS),
            );
            let current_days = sync.cached_range_days.max(0);
            if range_days <= current_days {
                return Ok(activity_refresh_output(sync, sessions, 0));
            }
            let from_date = activity_iso_from_ms(now_ms - range_days * ACTIVITY_DAY_MS);
            let to_date = if current_days > 0 {
                activity_iso_from_ms(now_ms - current_days * ACTIVITY_DAY_MS)
            } else {
                String::new()
            };
            let rows = read_self_activity_source_slice(db, &owner_user_id, &from_date, &to_date)?;
            let computed =
                build_sessions_from_gamelog(&rows, now_ms, false, &sync.source_last_created_at);
            if !computed.is_empty() {
                sessions = merge_sessions_with_gap(&computed, &sessions, PLAY_SESSION_MERGE_GAP_MS);
            }
            sync.cached_range_days = range_days;
            sync.updated_at = now_iso;
            db.with_store(|store| {
                write_activity_snapshot(store, user_id, user_id, &sync, &sessions, None)
            })?;
            Ok(activity_refresh_output(sync, sessions, rows.len()))
        }
    }
}

pub fn activity_sync_state_get(
    db: &DatabaseService,
    user_id: String,
) -> Result<Option<ActivitySyncStateOutput>, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| read_activity_sync_state(store, &user_id, &user_id))
}

pub fn activity_sessions_get(
    db: &DatabaseService,
    user_id: String,
) -> Result<Vec<ActivitySessionOutput>, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(Vec::new());
    }
    db.with_store(|store| {
        let mut rows = ActivityRepo::new(store).list_sessions(&user_id, &user_id, None, None)?;
        rows.sort_by_key(|r| r.start_at);
        Ok(rows
            .into_iter()
            .map(|r| ActivitySessionOutput {
                start: r.start_at,
                end: r.end_at,
                is_open_tail: r.is_open_tail,
                source_revision: r.source_revision,
            })
            .collect())
    })
}

pub fn activity_bucket_cache_get(
    db: &DatabaseService,
    query: ActivityBucketCacheQueryInput,
) -> Result<Option<ActivityBucketCacheOutput>, Error> {
    let owner = normalize_text(query.owner_user_id.as_str());
    if owner.is_empty() {
        return Ok(None);
    }
    let target_user_id = normalize_text(query.target_user_id);
    let range_days = value_as_i64(&query.range_days);
    let view_kind = query.view_kind;
    let exclude_key = normalize_text(query.exclude_key);
    db.with_store(|store| {
        let rec = ActivityRepo::new(store).get_bucket_cache(
            &owner,
            &owner,
            &target_user_id,
            range_days,
            view_kind.as_str(),
            &exclude_key,
        )?;
        Ok(rec.map(|r| ActivityBucketCacheOutput {
            owner_user_id: OwnerId::new(r.user_id),
            target_user_id: r.target_user_id,
            range_days: r.range_days,
            view_kind,
            exclude_key: r.exclude_key,
            bucket_version: r.bucket_version,
            built_from_cursor: r.built_from_cursor,
            raw_buckets: serde_json::from_str(&r.raw_buckets_json)
                .unwrap_or_else(|_| Value::Array(Vec::new())),
            normalized_buckets: serde_json::from_str(&r.normalized_buckets_json)
                .unwrap_or_else(|_| Value::Array(Vec::new())),
            summary: serde_json::from_str(&r.summary_json).unwrap_or_else(|_| json!({})),
            built_at: r.built_at,
        }))
    })
}

pub fn activity_sync_state_upsert(
    db: &DatabaseService,
    entry: ActivitySyncStateInput,
) -> Result<(), Error> {
    let user_id = normalize_text(&entry.user_id);
    let rec = ActivitySyncStateRecord {
        user_id: user_id.clone(),
        updated_at: entry.updated_at,
        is_self: entry.is_self,
        source_last_created_at: entry.source_last_created_at,
        pending_session_start_at: entry.pending_session_start_at.map(|v| value_as_i64(&v)),
        cached_range_days: value_as_i64(&entry.cached_range_days),
    };
    db.with_store(|store| {
        ActivityRepo::new(store).upsert_sync_state(&user_id, &rec)?;
        Ok(())
    })
}

pub fn activity_sessions_replace(
    db: &DatabaseService,
    user_id: String,
    sessions: Vec<ActivitySessionInput>,
) -> Result<(), Error> {
    let user_id = normalize_text(user_id);
    db.with_store(|store| {
        let mut wb = store.batch();
        delete_sessions_in_batch(store, &mut wb, &user_id, &user_id, None)?;
        insert_activity_sessions_in_batch(&mut wb, &user_id, &user_id, &sessions)?;
        wb.commit()?;
        Ok(())
    })
}

pub fn activity_sessions_append(
    db: &DatabaseService,
    user_id: String,
    sessions: Vec<ActivitySessionInput>,
    replace_from_start_at: Option<i64>,
) -> Result<(), Error> {
    let user_id = normalize_text(user_id);
    db.with_store(|store| {
        let mut wb = store.batch();
        if let Some(min_start) = replace_from_start_at {
            delete_sessions_in_batch(store, &mut wb, &user_id, &user_id, Some(min_start))?;
        }
        insert_activity_sessions_in_batch(&mut wb, &user_id, &user_id, &sessions)?;
        wb.commit()?;
        Ok(())
    })
}

pub fn activity_bucket_cache_upsert(
    db: &DatabaseService,
    entry: ActivityBucketCacheInput,
) -> Result<(), Error> {
    let owner = normalize_text(entry.owner_user_id.as_str());
    let rec = ActivityBucketCacheRecord {
        user_id: owner.clone(),
        target_user_id: normalize_text(entry.target_user_id),
        range_days: value_as_i64(&entry.range_days),
        view_kind: entry.view_kind.as_str().to_owned(),
        exclude_key: normalize_text(entry.exclude_key),
        bucket_version: value_as_i64(&entry.bucket_version),
        built_from_cursor: entry.built_from_cursor,
        raw_buckets_json: entry.raw_buckets.to_string(),
        normalized_buckets_json: entry.normalized_buckets.to_string(),
        summary_json: entry.summary.to_string(),
        built_at: entry.built_at,
    };
    db.with_store(|store| {
        ActivityRepo::new(store).put_bucket_cache(&owner, &rec)?;
        Ok(())
    })
}

pub(crate) const ACTIVITY_FULL_CACHE_BATCH_DAYS: i64 = 30;
pub(crate) const ACTIVITY_INITIAL_RANGE_DAYS: i64 = 90;
pub(super) const ACTIVITY_MAX_RANGE_DAYS: i64 = 3650;
pub(crate) const ACTIVITY_DAY_MS: i64 = 86_400_000;
