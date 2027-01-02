use chrono::{Duration, SecondsFormat, Utc};
use vrcx_0_contracts::browse_history::{
    BrowseHistoryCursor, BrowseHistoryEntityKind, BrowseHistoryItemOutput, BrowseHistoryPageOutput,
    BrowseHistoryQueryInput, BrowseHistoryRecordInput,
};
use vrcx_0_store_fjall::keys::{composite_key, parse_iso_to_ms, tagged_entity_prefix, tags};
use vrcx_0_store_fjall::{BrowseHistoryKind, BrowseHistoryRecord, FjallStore, Partition};

use crate::common::{normalize_text, now_iso};
use crate::config;
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

const RETENTION_CONFIG_KEY: &str = "browseHistoryRetentionDays";
const DEFAULT_RETENTION_DAYS: i64 = 30;
const OFF_RETENTION_DAYS: i64 = -1;
const ALLOWED_RETENTION_DAYS: [i64; 6] = [OFF_RETENTION_DAYS, 0, 7, 30, 90, 365];
const DEFAULT_PAGE_LIMIT: i64 = 120;
const MAX_PAGE_LIMIT: i64 = 200;

fn to_store_kind(kind: BrowseHistoryEntityKind) -> BrowseHistoryKind {
    match kind {
        BrowseHistoryEntityKind::User => BrowseHistoryKind::User,
        BrowseHistoryEntityKind::World => BrowseHistoryKind::World,
        BrowseHistoryEntityKind::Avatar => BrowseHistoryKind::Avatar,
        BrowseHistoryEntityKind::Group => BrowseHistoryKind::Group,
    }
}

fn from_store_kind(kind: BrowseHistoryKind) -> BrowseHistoryEntityKind {
    match kind {
        BrowseHistoryKind::User => BrowseHistoryEntityKind::User,
        BrowseHistoryKind::World => BrowseHistoryEntityKind::World,
        BrowseHistoryKind::Avatar => BrowseHistoryEntityKind::Avatar,
        BrowseHistoryKind::Group => BrowseHistoryEntityKind::Group,
    }
}

fn entity_kind_as_str(kind: BrowseHistoryEntityKind) -> &'static str {
    to_store_kind(kind).as_str()
}

fn normalized_retention_days(value: i64) -> i64 {
    if ALLOWED_RETENTION_DAYS.contains(&value) {
        value
    } else {
        DEFAULT_RETENTION_DAYS
    }
}

pub fn browse_history_retention_days_get(db: &DatabaseService) -> Result<i64, Error> {
    let value = config::get_string(
        db,
        RETENTION_CONFIG_KEY,
        &DEFAULT_RETENTION_DAYS.to_string(),
    )?;
    Ok(normalized_retention_days(
        value.parse().unwrap_or(DEFAULT_RETENTION_DAYS),
    ))
}

fn retention_cutoff(retention_days: i64) -> Option<String> {
    (retention_days > 0).then(|| {
        (Utc::now() - Duration::days(retention_days)).to_rfc3339_opts(SecondsFormat::Millis, true)
    })
}

fn prune_before_cutoff(
    store: &FjallStore,
    owner_filter: Option<&str>,
    cutoff: &str,
) -> Result<usize, Error> {
    let prefix = match owner_filter {
        Some(owner) => tagged_entity_prefix(tags::PRIMARY, owner),
        None => vec![tags::PRIMARY, 0],
    };
    let rows = store.scan_prefix_typed::<BrowseHistoryRecord>(Partition::BrowseHistory, prefix)?;
    let mut batch = store.batch();
    let mut deleted = 0usize;
    for (key, rec) in rows {
        if rec.last_viewed_at.as_str() < cutoff {
            batch.delete(Partition::BrowseHistory, key)?;
            deleted += 1;
        }
    }
    if deleted > 0 {
        batch.commit()?;
    }
    Ok(deleted)
}

pub fn browse_history_retention_days_set(
    db: &DatabaseService,
    retention_days: i64,
) -> Result<i64, Error> {
    if !ALLOWED_RETENTION_DAYS.contains(&retention_days) {
        return Err(Error::InvalidData(
            "Browse history retention must be off, 0, 7, 30, 90, or 365 days.".into(),
        ));
    }
    config::set_string(db, RETENTION_CONFIG_KEY, &retention_days.to_string())?;
    if let Some(cutoff) = retention_cutoff(retention_days) {
        db.with_store(|store| {
            prune_before_cutoff(store, None, &cutoff)?;
            Ok(())
        })?;
    }
    Ok(retention_days)
}

pub fn browse_history_record(
    db: &DatabaseService,
    input: BrowseHistoryRecordInput,
) -> Result<(), Error> {
    let owner_user_id = normalize_text(input.owner_user_id.as_str());
    let entity_id = normalize_text(input.entity_id);
    let is_own_profile =
        input.entity_kind == BrowseHistoryEntityKind::User && entity_id == owner_user_id;
    if owner_user_id.is_empty() || entity_id.is_empty() || is_own_profile {
        return Ok(());
    }

    let retention_days = browse_history_retention_days_get(db)?;
    if retention_days == OFF_RETENTION_DAYS {
        return Ok(());
    }
    let viewed_at = now_iso();
    let title = normalize_text(input.title);
    let image_url = normalize_text(input.image_url);
    let kind = to_store_kind(input.entity_kind);
    let visit_inc = i64::from(input.record_visit);

    db.with_store(|store| {
        if let Some(cutoff) = retention_cutoff(retention_days) {
            prune_before_cutoff(store, Some(&owner_user_id), &cutoff)?;
        }
        let pk = composite_key(tags::PRIMARY, &owner_user_id, kind.as_str(), &entity_id);
        let record = match store.get_typed::<BrowseHistoryRecord>(Partition::BrowseHistory, &pk)? {
            Some(mut existing) => {
                if !title.is_empty() {
                    existing.title = title;
                }
                if !image_url.is_empty() {
                    existing.image_url = image_url;
                }
                if input.record_visit {
                    existing.last_viewed_at_ms = parse_iso_to_ms(&viewed_at);
                    existing.last_viewed_at = viewed_at;
                }
                existing.view_count += visit_inc;
                existing
            }
            None => BrowseHistoryRecord {
                owner_user_id: owner_user_id.clone(),
                entity_kind: kind,
                entity_id: entity_id.clone(),
                title,
                image_url,
                first_viewed_at: viewed_at.clone(),
                last_viewed_at_ms: parse_iso_to_ms(&viewed_at),
                last_viewed_at: viewed_at,
                view_count: visit_inc,
            },
        };
        store.put_typed(Partition::BrowseHistory, &pk, &record)?;
        Ok(())
    })
}

fn item_from_record(rec: BrowseHistoryRecord) -> BrowseHistoryItemOutput {
    BrowseHistoryItemOutput {
        entity_kind: from_store_kind(rec.entity_kind),
        entity_id: rec.entity_id,
        title: rec.title,
        image_url: rec.image_url,
        first_viewed_at: rec.first_viewed_at,
        last_viewed_at: rec.last_viewed_at,
        view_count: rec.view_count,
    }
}

pub fn browse_history_query(
    db: &DatabaseService,
    input: BrowseHistoryQueryInput,
) -> Result<BrowseHistoryPageOutput, Error> {
    let owner_user_id = normalize_text(input.owner_user_id.as_str());
    if owner_user_id.is_empty() {
        return Ok(BrowseHistoryPageOutput {
            items: Vec::new(),
            next_cursor: None,
        });
    }

    let limit = if input.limit > 0 {
        input.limit.min(MAX_PAGE_LIMIT)
    } else {
        DEFAULT_PAGE_LIMIT
    };
    let search = normalize_text(input.search).to_lowercase();
    let retention_days = browse_history_retention_days_get(db)?;
    let cutoff = retention_cutoff(retention_days);
    let date_from = normalize_text(input.date_from);
    let date_to = normalize_text(input.date_to);
    let cursor = input.cursor.map(|c| {
        (
            normalize_text(c.last_viewed_at),
            entity_kind_as_str(c.entity_kind).to_string(),
            normalize_text(c.entity_id),
        )
    });

    db.with_store(|store| {
        let prefix = tagged_entity_prefix(tags::PRIMARY, &owner_user_id);
        let rows =
            store.scan_prefix_typed::<BrowseHistoryRecord>(Partition::BrowseHistory, prefix)?;
        let mut items: Vec<BrowseHistoryItemOutput> = rows
            .into_iter()
            .map(|(_, rec)| rec)
            .filter(|rec| {
                if rec.view_count <= 0 {
                    return false;
                }
                if let Some(ref c) = cutoff {
                    if rec.last_viewed_at.as_str() < c.as_str() {
                        return false;
                    }
                }
                if let Some(kind) = input.entity_kind {
                    if rec.entity_kind != to_store_kind(kind) {
                        return false;
                    }
                }
                if !search.is_empty()
                    && !rec.title.to_lowercase().contains(&search)
                    && !rec.entity_id.to_lowercase().contains(&search)
                {
                    return false;
                }
                if !date_from.is_empty() && rec.last_viewed_at.as_str() < date_from.as_str() {
                    return false;
                }
                if !date_to.is_empty() && rec.last_viewed_at.as_str() > date_to.as_str() {
                    return false;
                }
                if let Some((ref c_ts, ref c_kind, ref c_id)) = cursor {
                    let kind_str = rec.entity_kind.as_str();
                    let after = rec.last_viewed_at.as_str() < c_ts.as_str()
                        || (rec.last_viewed_at.as_str() == c_ts.as_str()
                            && kind_str > c_kind.as_str())
                        || (rec.last_viewed_at.as_str() == c_ts.as_str()
                            && kind_str == c_kind.as_str()
                            && rec.entity_id.as_str() > c_id.as_str());
                    if !after {
                        return false;
                    }
                }
                true
            })
            .map(item_from_record)
            .collect();

        items.sort_by(|a, b| {
            b.last_viewed_at
                .cmp(&a.last_viewed_at)
                .then_with(|| {
                    entity_kind_as_str(a.entity_kind).cmp(entity_kind_as_str(b.entity_kind))
                })
                .then_with(|| a.entity_id.cmp(&b.entity_id))
        });

        let has_more = items.len() > limit as usize;
        if has_more {
            items.truncate(limit as usize);
        }
        let next_cursor = (has_more && !items.is_empty()).then(|| {
            let item = items.last().expect("checked non-empty browse history page");
            BrowseHistoryCursor {
                last_viewed_at: item.last_viewed_at.clone(),
                entity_kind: item.entity_kind,
                entity_id: item.entity_id.clone(),
            }
        });

        Ok(BrowseHistoryPageOutput { items, next_cursor })
    })
}

pub fn browse_history_delete(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    entity_kind: BrowseHistoryEntityKind,
    entity_id: String,
) -> Result<i64, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    let entity_id = normalize_text(entity_id);
    let kind = to_store_kind(entity_kind);
    db.with_store(|store| {
        let pk = composite_key(tags::PRIMARY, &owner_user_id, kind.as_str(), &entity_id);
        let existed = store.get_bytes(Partition::BrowseHistory, &pk)?.is_some();
        if existed {
            store.delete_bytes(Partition::BrowseHistory, &pk)?;
            Ok(1)
        } else {
            Ok(0)
        }
    })
}

pub fn browse_history_clear(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    entity_kind: Option<BrowseHistoryEntityKind>,
) -> Result<i64, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    db.with_store(|store| {
        let prefix = match entity_kind {
            Some(kind) => {
                let mut p = tagged_entity_prefix(tags::PRIMARY, &owner_user_id);
                p.extend_from_slice(to_store_kind(kind).as_str().as_bytes());
                p.push(0);
                p
            }
            None => tagged_entity_prefix(tags::PRIMARY, &owner_user_id),
        };
        let deleted = store.delete_prefix(Partition::BrowseHistory, prefix)?;
        Ok(deleted as i64)
    })
}

#[cfg(test)]
mod tests;
