//! Reading the history page by page, finding missing names and deleting.

use chrono::{Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::model::{Entry, real_name};
use crate::features::people::host::{input, value};
use crate::state::State;
use crate::store::Load;

pub const PAGE: usize = 80;
const NAME_LOOKUPS: usize = 100;

/// The UTC instant a local day starts, or ends; empty for no day.
pub fn day_bound(day: &str, end: bool) -> String {
    let Ok(date) = NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d") else {
        return String::new();
    };
    let time = if end {
        date.and_hms_milli_opt(23, 59, 59, 999)
    } else {
        date.and_hms_milli_opt(0, 0, 0, 0)
    };
    time.and_then(|time| Local.from_local_datetime(&time).earliest())
        .map(|time| time.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true))
        .unwrap_or_default()
}

/// The query for the filters in force, before the paging fields.
fn query(s: &State) -> Value {
    let log = &s.features.people.log;
    let hidden: &[&str] = if s.features.people.prefs.hide_unfriends
        && !log.types.iter().any(|t| t == "Unfriend")
    {
        &["Unfriend"]
    } else {
        &[]
    };
    json!({
        "userId": s.store.me(),
        "targetUserId": log.target.as_ref().map_or("", |t| t.0.as_str()),
        "types": log.types,
        "excludedTypes": hidden,
        "dateFrom": day_bound(&log.from, false),
        "dateTo": day_bound(&log.to, true),
    })
}

fn fetch(
    s: &State,
    request: Value,
    land: impl FnOnce(&mut State, Result<Vec<Entry>, String>) + Send + 'static,
) {
    s.backend.blocking(
        "friend_log_history_query",
        move |host| -> Result<Vec<Entry>, String> {
            let rows = host
                .local_data()
                .friend_log_history_query(input(request)?)
                .map_err(|error| error.to_string())?;
            Vec::<Entry>::deserialize(value(rows)?).map_err(|error| error.to_string())
        },
        move |s, result, _tx| land(s, result),
    );
}

/// The newest entries, or every match when searching. `keep` asks again for as
/// many as are already loaded, so a live refresh does not shorten the list.
pub fn load(s: &mut State, keep: bool) {
    let log = &mut s.features.people.log;
    log.request += 1;
    log.loading_older = false;
    log.older_failed = false;
    log.has_more = false;
    if !keep {
        log.rows.clear();
        log.shown.clear();
        log.detail.clear();
        log.attempted.clear();
        log.window_before = None;
        log.load = Load::Loading;
    }
    if s.store.me().is_empty() {
        s.features.people.log.load = Load::Idle;
        return;
    }
    let log = &s.features.people.log;
    let generation = log.request;
    let searching = log.searching();
    let limit = PAGE.max(log.rows.len());
    let mut request = query(s);
    if !searching {
        request["limit"] = json!(limit);
        if let Some((created_at, row_id)) = &s.features.people.log.window_before {
            request["cursor"] = json!({ "createdAt": created_at, "rowId": row_id });
        }
    }
    fetch(s, request, move |s, result| {
        let log = &mut s.features.people.log;
        if log.request != generation {
            return;
        }
        match result {
            Ok(rows) => {
                log.has_more = !searching && rows.len() >= limit;
                log.cursor = rows.last().map(|row| (row.created_at.clone(), row.row_id));
                log.rows = rows.into_iter().filter(|row| !row.user_id.trim().is_empty()).collect();
                log.load = Load::Ready;
                super::refilter(s);
                resolve_names(s);
            }
            Err(error) => log.load = Load::Failed(error),
        }
    });
}

pub fn load_older(s: &mut State) {
    let log = &s.features.people.log;
    if log.loading_older || !log.has_more || log.load != Load::Ready || log.searching() {
        return;
    }
    let Some((created_at, row_id)) = log.cursor.clone() else { return };
    let generation = log.request;
    let mut request = query(s);
    request["cursor"] = json!({ "createdAt": created_at, "rowId": row_id });
    request["limit"] = json!(PAGE);
    let log = &mut s.features.people.log;
    log.loading_older = true;
    log.older_failed = false;
    fetch(s, request, move |s, result| {
        let limit = PAGE.max(s.features.people.prefs.max_rows);
        let log = &mut s.features.people.log;
        if log.request != generation {
            return;
        }
        log.loading_older = false;
        match result {
            Ok(older) => {
                log.has_more = older.len() >= PAGE;
                log.cursor = older.last().map(|row| (row.created_at.clone(), row.row_id));
                let seen: std::collections::HashSet<i64> =
                    log.rows.iter().map(|row| row.row_id).collect();
                log.rows.extend(
                    older
                        .into_iter()
                        .filter(|row| !row.user_id.trim().is_empty() && !seen.contains(&row.row_id)),
                );
                trim(&mut s.features.people.log, limit);
                super::refilter(s);
                resolve_names(s);
            }
            Err(_) => log.older_failed = true,
        }
    });
}

/// Drops the newest entries once more than `limit` are held. "Back to latest"
/// fetches them again.
pub fn trim(log: &mut super::State, limit: usize) {
    let Some(over) = log.rows.len().checked_sub(limit).filter(|over| *over > 0) else { return };
    log.window_before = log.rows.get(over - 1).map(|row| (row.created_at.clone(), row.row_id));
    log.rows.drain(..over);
}

/// Stops the name lookups still out, so they can be asked again on return.
pub fn cancel_lookups(s: &mut State) {
    let log = &mut s.features.people.log;
    if log.pending.is_empty() {
        return;
    }
    let ids = std::mem::take(&mut log.pending);
    log.attempted.clear();
    s.backend.blocking(
        "friend_log_names_cancel",
        move |host| {
            for id in &ids {
                host.cancel_friend_log_name_resolution(id);
            }
            Ok::<(), String>(())
        },
        |_, _, _| {},
    );
}

/// The ids with no usable name anywhere, not asked about yet.
fn nameless(s: &State) -> Vec<String> {
    let log = &s.features.people.log;
    let mut missing: Vec<String> = Vec::new();
    for row in &log.rows {
        let id = &row.user_id;
        if real_name(&row.display_name, id).is_some()
            || s.store.roster.friends.get(id).is_some_and(|f| real_name(&f.name, id).is_some())
            || log.attempted.contains(id)
            || missing.contains(id)
        {
            continue;
        }
        missing.push(id.clone());
        if missing.len() >= NAME_LOOKUPS {
            break;
        }
    }
    missing
}

/// Asks the runtime for names the stored entries lack.
pub fn resolve_names(s: &mut State) {
    let missing = nameless(s);
    if missing.is_empty() {
        return;
    }
    let log = &mut s.features.people.log;
    log.attempted.extend(missing.iter().cloned());
    log.lookups += 1;
    let owner = log.owner.clone();
    let request_id = format!("people-log-{}-{}", owner, log.lookups);
    log.pending.push(request_id.clone());
    let asked = request_id.clone();
    let request = json!({
        "requestId": request_id,
        "userIds": missing,
    });
    s.backend.call(
        "friend_log_names_resolve",
        move |host| async move {
            let names = host
                .resolve_friend_log_names(input(request)?)
                .await
                .map_err(|error| error.to_string())?;
            value(names)
        },
        move |s, result, _tx| {
            let pending = &mut s.features.people.log.pending;
            let cancelled = !pending.contains(&asked);
            pending.retain(|id| *id != asked);
            if cancelled || s.features.people.log.owner != owner {
                return;
            }
            // A failed lookup leaves "Unknown" in the list, which says it.
            let Ok(names) = result else { return };
            for name in names.as_array().into_iter().flatten() {
                let text = |key: &str| name.get(key).and_then(Value::as_str).unwrap_or_default();
                if !text("displayName").is_empty() {
                    s.features
                        .people
                        .log
                        .names
                        .insert(text("userId").to_owned(), text("displayName").to_owned());
                }
            }
            super::refilter(s);
            resolve_names(s);
        },
    );
}

pub fn delete(s: &mut State, row: Entry) {
    let me = s.store.me().to_owned();
    let log = &mut s.features.people.log;
    if me.is_empty() || log.owner != me {
        return;
    }
    let key = row.key();
    log.deleting = Some(key.clone());
    let request = json!({
        "rowId": row.row_id,
        "createdAt": row.created_at,
        "type": row.r#type,
        "userId": row.user_id,
        "displayName": row.display_name,
        "previousDisplayName": row.previous_display_name,
        "trustLevel": row.trust_level,
        "previousTrustLevel": row.previous_trust_level,
        "friendNumber": row.friend_number,
    });
    let owner = me.clone();
    s.backend.blocking(
        "friend_log_history_delete",
        move |host| -> Result<i64, String> {
            host.local_data()
                .friend_log_history_delete(owner, input(request)?)
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            if s.store.me() != me {
                return;
            }
            let log = &mut s.features.people.log;
            log.deleting = None;
            match result {
                Ok(affected) if affected > 0 => {
                    log.rows.retain(|row| row.key() != key);
                    log.detail = crate::i18n::t(
                        "ui.people.log_deleted",
                        "Deleted one friend history entry.",
                    );
                    super::refilter(s);
                }
                Ok(_) => {
                    log.detail = crate::i18n::t(
                        "ui.people.log_nothing_deleted",
                        "Nothing was deleted. Refresh and try again.",
                    );
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}
