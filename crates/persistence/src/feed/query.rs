use std::collections::HashSet;

use vrcx_0_store_fjall::keys::{parse_iso_to_ms, tagged_ts_range, tags};
use vrcx_0_store_fjall::{FeedKind, FeedRecord, Partition};

use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

use super::types::*;

const FEED_GPS_SOURCE_RANK: i64 = 60;
const FEED_ONLINE_OFFLINE_SOURCE_RANK: i64 = 50;
const FEED_STATUS_SOURCE_RANK: i64 = 40;
const FEED_AVATAR_SOURCE_RANK: i64 = 30;
const FEED_BIO_SOURCE_RANK: i64 = 20;

fn source_rank_for(rec: &FeedRecord) -> i64 {
    match rec.effective_kind() {
        FeedKind::Gps => FEED_GPS_SOURCE_RANK,
        FeedKind::OnlineOffline => FEED_ONLINE_OFFLINE_SOURCE_RANK,
        FeedKind::Status => FEED_STATUS_SOURCE_RANK,
        FeedKind::Avatar => FEED_AVATAR_SOURCE_RANK,
        FeedKind::Bio => FEED_BIO_SOURCE_RANK,
        FeedKind::SelfProfile => 10,
        FeedKind::FriendLog => 5,
    }
}

fn opt_non_empty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

fn feed_row_from_record(rec: FeedRecord) -> FeedRowOutput {
    let kind = rec.effective_kind();
    let rank = source_rank_for(&rec);
    let r#type = match kind {
        FeedKind::Gps => Some("GPS".to_string()),
        FeedKind::Status => Some("Status".to_string()),
        FeedKind::Bio => Some("Bio".to_string()),
        FeedKind::Avatar => Some("Avatar".to_string()),
        FeedKind::OnlineOffline => opt_non_empty(rec.event_type),
        FeedKind::SelfProfile => opt_non_empty(rec.event_type),
        FeedKind::FriendLog => opt_non_empty(rec.event_type),
    };
    FeedRowOutput {
        row_id: Some(crate::game_log::store_helpers::seq_to_row_id(rec.seq)),
        source_rank: Some(rank),
        created_at: opt_non_empty(rec.created_at),
        user_id: opt_non_empty(rec.user_id),
        display_name: opt_non_empty(rec.display_name),
        r#type,
        location: opt_non_empty(rec.location),
        world_name: opt_non_empty(rec.world_name),
        previous_location: opt_non_empty(rec.previous_location),
        time: match kind {
            FeedKind::Gps | FeedKind::OnlineOffline => Some(rec.time_ms),
            _ => None,
        },
        group_name: opt_non_empty(rec.group_name),
        status: opt_non_empty(rec.status),
        status_description: opt_non_empty(rec.status_description),
        previous_status: opt_non_empty(rec.previous_status),
        previous_status_description: opt_non_empty(rec.previous_status_description),
        bio: opt_non_empty(rec.bio),
        previous_bio: opt_non_empty(rec.previous_bio),
        owner_id: opt_non_empty(rec.owner_id),
        avatar_name: opt_non_empty(rec.avatar_name),
        current_avatar_image_url: opt_non_empty(rec.avatar_image_url),
        current_avatar_thumbnail_image_url: opt_non_empty(rec.avatar_thumbnail_url),
        current_avatar_tags: None,
        previous_owner_id: None,
        previous_avatar_name: None,
        previous_current_avatar_image_url: opt_non_empty(rec.previous_avatar_image_url),
        previous_current_avatar_thumbnail_image_url: opt_non_empty(
            rec.previous_avatar_thumbnail_url,
        ),
        previous_current_avatar_tags: None,
        owner_user_id: None,
    }
}

fn contains_ci(haystack: &str, needle_lower: &str) -> bool {
    !haystack.is_empty() && haystack.to_lowercase().contains(needle_lower)
}

fn matches_kind(rec: &FeedRecord, flags: &FeedFilterFlags) -> bool {
    match rec.effective_kind() {
        FeedKind::Gps => flags.gps,
        FeedKind::Status => flags.status,
        FeedKind::Bio => flags.bio,
        FeedKind::Avatar => flags.avatar,
        FeedKind::OnlineOffline => {
            if rec.event_type == "Online" {
                flags.online
            } else if rec.event_type == "Offline" {
                flags.offline
            } else {
                flags.online || flags.offline
            }
        }
        FeedKind::SelfProfile | FeedKind::FriendLog => false,
    }
}

fn matches_search(rec: &FeedRecord, search: &str, search_lower: &str, instance_mode: bool) -> bool {
    if search_lower.is_empty() {
        return true;
    }
    if instance_mode {
        return match rec.effective_kind() {
            FeedKind::Gps => {
                contains_ci(&rec.location, search_lower)
                    || contains_ci(&rec.previous_location, search_lower)
            }
            FeedKind::OnlineOffline => contains_ci(&rec.location, search_lower),
            _ => false,
        };
    }
    match rec.effective_kind() {
        FeedKind::Gps => {
            contains_ci(&rec.display_name, search_lower)
                || contains_ci(&rec.location, search_lower)
                || contains_ci(&rec.world_name, search_lower)
                || contains_ci(&rec.previous_location, search_lower)
                || contains_ci(&rec.group_name, search_lower)
        }
        FeedKind::Status => {
            contains_ci(&rec.display_name, search_lower)
                || contains_ci(&rec.status, search_lower)
                || contains_ci(&rec.status_description, search_lower)
                || contains_ci(&rec.previous_status, search_lower)
                || contains_ci(&rec.previous_status_description, search_lower)
        }
        FeedKind::Bio => {
            contains_ci(&rec.display_name, search_lower)
                || contains_ci(&rec.bio, search_lower)
                || contains_ci(&rec.previous_bio, search_lower)
        }
        FeedKind::Avatar => {
            contains_ci(&rec.display_name, search_lower)
                || contains_ci(&rec.avatar_name, search_lower)
                || (search == "private" && rec.user_id == rec.owner_id)
                || (search == "public" && rec.user_id != rec.owner_id)
        }
        FeedKind::OnlineOffline => {
            contains_ci(&rec.display_name, search_lower)
                || contains_ci(&rec.location, search_lower)
                || contains_ci(&rec.world_name, search_lower)
                || contains_ci(&rec.group_name, search_lower)
        }
        FeedKind::SelfProfile | FeedKind::FriendLog => false,
    }
}

fn query_feed_rows(
    db: &DatabaseService,
    query: &FeedRowsQueryInput,
    should_interrupt: Option<Box<dyn Fn() -> bool + Send + Sync>>,
) -> Result<Vec<FeedRowOutput>, Error> {
    let owner = normalize_text(&query.user_id);
    normalize_user_table_prefix(&owner)?;

    let max_entries = if query.max_entries > 0 {
        query.max_entries as usize
    } else {
        500
    };
    let search = normalize_text(&query.search);
    let search_lower = search.to_lowercase();
    let instance_mode = query.mode == FeedQueryMode::Instance
        || (query.mode == FeedQueryMode::Search
            && (search.starts_with("wrld_") || search.starts_with("grp_")));
    let flags = feed_filter_flags(&query.filters, !instance_mode);

    let vip_set: HashSet<&str> = query.vip_list.iter().map(String::as_str).collect();
    let scoped_set: HashSet<&str> = query.scoped_user_ids.iter().map(String::as_str).collect();
    let excluded_set: HashSet<&str> = query.excluded_user_ids.iter().map(String::as_str).collect();
    let hidden_loc_set: HashSet<&str> = query
        .location_hidden_user_ids
        .iter()
        .map(String::as_str)
        .collect();

    let from_ms = (!query.date_from.trim().is_empty()).then(|| parse_iso_to_ms(&query.date_from));
    let to_ms = (!query.date_to.trim().is_empty()).then(|| parse_iso_to_ms(&query.date_to));
    let cursor = query
        .cursor
        .as_ref()
        .filter(|c| !c.created_at.trim().is_empty() && c.row_id > 0)
        .map(|c| {
            (
                parse_iso_to_ms(&c.created_at),
                c.created_at.as_str(),
                c.source_rank,
                c.row_id,
            )
        });

    db.with_store(|store| {
        let range = tagged_ts_range(tags::PRIMARY, &owner, from_ms, to_ms);
        let scanned = store.scan_range_typed::<FeedRecord, _, _>(Partition::Feed, range, None)?;
        let mut results = Vec::with_capacity(max_entries.min(64));

        for (idx, (_, rec)) in scanned.into_iter().enumerate() {
            if idx % 256 == 0 {
                if let Some(ref check) = should_interrupt {
                    if check() {
                        return Err(Error::Database("query interrupted".into()));
                    }
                }
            }
            if !matches_kind(&rec, &flags) {
                continue;
            }
            let uid = rec.user_id.as_str();
            if !vip_set.is_empty() && !vip_set.contains(uid) {
                continue;
            }
            if !scoped_set.is_empty() && !scoped_set.contains(uid) {
                continue;
            }
            if excluded_set.contains(uid) {
                continue;
            }
            if rec.effective_kind() == FeedKind::Gps && hidden_loc_set.contains(uid) {
                continue;
            }
            if let Some(from) = from_ms {
                if rec.created_at_ms < from {
                    continue;
                }
            }
            if let Some(to) = to_ms {
                if rec.created_at_ms > to {
                    continue;
                }
            }
            if let Some((c_ms, c_iso, c_rank, c_id)) = cursor {
                let r_rank = source_rank_for(&rec);
                let r_key = (
                    rec.created_at_ms,
                    r_rank,
                    crate::game_log::store_helpers::seq_to_row_id(rec.seq),
                );
                let c_key = (c_ms, c_rank, c_id);
                if r_key >= c_key && !(rec.created_at_ms == c_ms && rec.created_at.as_str() < c_iso)
                {
                    continue;
                }
            }
            if query.mode != FeedQueryMode::Lookup
                && !matches_search(&rec, &search, &search_lower, instance_mode)
            {
                continue;
            }
            results.push(rec);
        }

        // Exact sort matching SQLite: created_at_ms DESC, source_rank DESC, id DESC
        results.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| source_rank_for(b).cmp(&source_rank_for(a)))
                .then_with(|| b.seq.cmp(&a.seq))
        });
        results.truncate(max_entries);
        Ok(results.into_iter().map(feed_row_from_record).collect())
    })
}

pub fn feed_rows_query(
    db: &DatabaseService,
    query: FeedRowsQueryInput,
) -> Result<Vec<FeedRowOutput>, Error> {
    query_feed_rows(db, &query, None)
}

pub fn feed_rows_query_interruptible<F>(
    db: &DatabaseService,
    query: FeedRowsQueryInput,
    should_interrupt: F,
) -> Result<Vec<FeedRowOutput>, Error>
where
    F: Fn() -> bool + Send + Sync + 'static,
{
    query_feed_rows(db, &query, Some(Box::new(should_interrupt)))
}

pub fn feed_latest_query(
    db: &DatabaseService,
    query: FeedLatestQueryInput,
    live_entries: Vec<FeedLiveEntryInput>,
    watermark: i64,
    include_persisted_rows: bool,
) -> Result<FeedReadModelOutput, Error> {
    if query.favorites_only && query.favorite_user_ids.is_empty() {
        return Ok(FeedReadModelOutput {
            rows: Vec::new(),
            max_sequence: watermark,
            persisted_cursor: None,
            persisted_has_more: false,
        });
    }
    let rows = if include_persisted_rows {
        query_feed_rows(
            db,
            &FeedRowsQueryInput {
                user_id: query.user_id.clone(),
                mode: FeedQueryMode::Lookup,
                search: String::new(),
                filters: query.filters.clone(),
                vip_list: if query.favorites_only {
                    query.favorite_user_ids.clone()
                } else {
                    Vec::new()
                },
                scoped_user_ids: query.scoped_user_ids.clone(),
                excluded_user_ids: query.excluded_user_ids.clone(),
                location_hidden_user_ids: query.location_hidden_user_ids.clone(),
                max_entries: query.max_rows,
                date_from: String::new(),
                date_to: String::new(),
                cursor: None,
            },
            None,
        )?
    } else {
        Vec::new()
    };
    let persisted_cursor = rows.last().and_then(feed_cursor_from_row);
    let persisted_has_more =
        include_persisted_rows && query.max_rows > 0 && rows.len() >= query.max_rows as usize;
    let context = FeedLiveQueryParts {
        current_user_id: &query.user_id,
        filters: &query.filters,
        search: "",
        date_from: "",
        date_to: "",
        favorites_only: query.favorites_only,
        favorite_user_ids: &query.favorite_user_ids,
        scoped_user_ids: &query.scoped_user_ids,
        excluded_user_ids: &query.excluded_user_ids,
        location_hidden_user_ids: &query.location_hidden_user_ids,
        max_rows: query.max_rows,
    };
    let mut output = merge_feed_rows_with_live(rows, &live_entries, 0, context);
    output.max_sequence = watermark.max(output.max_sequence);
    output.persisted_cursor = persisted_cursor;
    output.persisted_has_more = persisted_has_more;
    Ok(output)
}

pub fn feed_search_query(
    db: &DatabaseService,
    query: FeedSearchQueryInput,
    live_entries: Vec<FeedLiveEntryInput>,
    watermark: i64,
    include_persisted_rows: bool,
) -> Result<FeedReadModelOutput, Error> {
    if query.favorites_only && query.favorite_user_ids.is_empty() {
        return Ok(FeedReadModelOutput {
            rows: Vec::new(),
            max_sequence: watermark,
            persisted_cursor: None,
            persisted_has_more: false,
        });
    }
    let rows = if include_persisted_rows {
        query_feed_rows(
            db,
            &FeedRowsQueryInput {
                user_id: query.user_id.clone(),
                mode: FeedQueryMode::Search,
                search: query.search.clone(),
                filters: query.filters.clone(),
                vip_list: if query.favorites_only {
                    query.favorite_user_ids.clone()
                } else {
                    Vec::new()
                },
                scoped_user_ids: query.scoped_user_ids.clone(),
                excluded_user_ids: query.excluded_user_ids.clone(),
                location_hidden_user_ids: query.location_hidden_user_ids.clone(),
                max_entries: query.max_rows,
                date_from: query.date_from.clone(),
                date_to: query.date_to.clone(),
                cursor: None,
            },
            None,
        )?
    } else {
        Vec::new()
    };
    let context = FeedLiveQueryParts {
        current_user_id: &query.user_id,
        filters: &query.filters,
        search: &query.search,
        date_from: &query.date_from,
        date_to: &query.date_to,
        favorites_only: query.favorites_only,
        favorite_user_ids: &query.favorite_user_ids,
        scoped_user_ids: &query.scoped_user_ids,
        excluded_user_ids: &query.excluded_user_ids,
        location_hidden_user_ids: &query.location_hidden_user_ids,
        max_rows: query.max_rows,
    };
    let mut output = merge_feed_rows_with_live(rows, &live_entries, 0, context);
    output.max_sequence = watermark.max(output.max_sequence);
    Ok(output)
}

#[derive(Default)]
struct FeedFilterFlags {
    pub(crate) gps: bool,
    pub(crate) status: bool,
    pub(crate) bio: bool,
    pub(crate) avatar: bool,
    pub(crate) online: bool,
    pub(crate) offline: bool,
}

fn feed_filter_flags(filters: &[FeedFilter], include_profile: bool) -> FeedFilterFlags {
    let mut flags = FeedFilterFlags {
        gps: true,
        status: include_profile,
        bio: include_profile,
        avatar: include_profile,
        online: true,
        offline: true,
    };
    if filters.is_empty() {
        return flags;
    }

    flags = FeedFilterFlags::default();
    for filter in filters {
        match filter {
            FeedFilter::Gps => flags.gps = true,
            FeedFilter::Status if include_profile => flags.status = true,
            FeedFilter::Bio if include_profile => flags.bio = true,
            FeedFilter::Avatar if include_profile => flags.avatar = true,
            FeedFilter::Online => flags.online = true,
            FeedFilter::Offline => flags.offline = true,
            FeedFilter::Status | FeedFilter::Bio | FeedFilter::Avatar => {}
        }
    }
    flags
}

fn feed_row_key(row: &FeedRowOutput) -> String {
    let entry_type = row.r#type.as_deref().unwrap_or_default();
    if let Some(row_id) = row.row_id {
        return format!("row:{entry_type}:{row_id}");
    }
    feed_row_content_key(row)
}

fn feed_cursor_from_row(row: &FeedRowOutput) -> Option<FeedCursorInput> {
    Some(FeedCursorInput {
        created_at: row.created_at.clone()?,
        source_rank: row.source_rank?,
        row_id: row.row_id?,
    })
}

fn feed_row_content_key(row: &FeedRowOutput) -> String {
    let entry_type = row.r#type.as_deref().unwrap_or_default();
    format!(
        "{entry_type}:{}:{}:{}",
        row.created_at.as_deref().unwrap_or_default(),
        row.user_id.as_deref().unwrap_or_default(),
        row.location.as_deref().unwrap_or_default()
    )
}

fn merge_feed_rows_with_live(
    rows: Vec<FeedRowOutput>,
    live_entries: &[FeedLiveEntryInput],
    min_live_sequence: i64,
    context: FeedLiveQueryParts<'_>,
) -> FeedReadModelOutput {
    let matcher = FeedLiveQueryMatcher::from_parts(context);
    let mut max_sequence = min_live_sequence;
    let mut matching_entries = Vec::new();

    for live_entry in live_entries
        .iter()
        .filter(|entry| entry.sequence > min_live_sequence)
    {
        max_sequence = max_sequence.max(live_entry.sequence);
        if matcher.matches(&live_entry.entry) {
            matching_entries.push(FeedRowOutput::from(&live_entry.entry));
        }
    }

    let max_rows = if context.max_rows > 0 {
        context.max_rows as usize
    } else {
        rows.len().saturating_add(matching_entries.len())
    };
    let mut live_content_keys = HashSet::new();
    let mut persisted_row_keys = HashSet::new();
    let mut output_rows = Vec::new();

    for entry in matching_entries.into_iter().rev() {
        if live_content_keys.insert(feed_row_content_key(&entry)) {
            output_rows.push(entry);
        }
    }
    for row in rows {
        if let Some(user_id) = row.user_id.as_ref() {
            if !matcher.matches_user_scope(user_id) {
                continue;
            }
        }
        if live_content_keys.contains(&feed_row_content_key(&row)) {
            continue;
        }
        if persisted_row_keys.insert(feed_row_key(&row)) {
            output_rows.push(row);
        }
    }
    output_rows.truncate(max_rows);

    FeedReadModelOutput {
        rows: output_rows,
        max_sequence,
        persisted_cursor: None,
        persisted_has_more: false,
    }
}

#[cfg(test)]
mod tests;
