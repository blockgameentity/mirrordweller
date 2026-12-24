use std::collections::BTreeMap;

use serde_json::Value;
pub use vrcx_0_contracts::{
    AvatarCacheOutput, AvatarTagOutput, AvatarTimeSpentOutput, AvatarUsageRow, AvatarWearSegment,
};
use vrcx_0_contracts::{AvatarTagInput, AvatarTagsPatchInput};
use vrcx_0_store_fjall::keys::{
    parse_iso_to_ms, tagged_entity_key, tagged_ts_key, tagged_ts_prefix,
};
use vrcx_0_store_fjall::{
    AvatarHistoryRecord, AvatarTagRecord, AvatarWearLogRecord, AvatarsRepo, CacheEntityRecord,
    FjallStore, Partition, WriteBatch,
};

use crate::activity::{activity_iso_from_ms, parse_activity_time_ms};
use crate::cache_entities::{cache_entity_record_from_input, CacheEntityInput};
use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::realtime::{normalize_user_table_prefix, AvatarHistoryUpsert, AvatarTimeSpentUpsert};
use crate::Error;

#[cfg(test)]
mod tests;

const AVATAR_TAG_HISTORY: u8 = b'h';
const AVATAR_TAG_WEAR: u8 = b'w';

fn output_from_record(rec: CacheEntityRecord) -> AvatarCacheOutput {
    AvatarCacheOutput {
        id: rec.id,
        author_id: rec.author_id,
        author_name: rec.author_name,
        created_at: rec.created_at,
        description: rec.description,
        image_url: rec.image_url,
        name: rec.name,
        release_status: rec.release_status.into(),
        thumbnail_image_url: rec.thumbnail_image_url,
        updated_at: rec.updated_at,
        version: rec.version,
    }
}

fn value_to_opt_color(color: &Value) -> Option<String> {
    if color.is_null() {
        None
    } else if let Some(s) = color.as_str() {
        Some(s.to_owned())
    } else {
        Some(color.to_string())
    }
}

fn opt_color_to_value(color: Option<String>) -> Value {
    match color {
        Some(s) => Value::String(s),
        None => Value::Null,
    }
}

fn value_to_tag_string(tag: &Value) -> String {
    match tag {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn avatar_cache_upsert(db: &DatabaseService, entry: CacheEntityInput) -> Result<i64, Error> {
    let record = cache_entity_record_from_input(entry)?;
    db.with_store(|store| {
        AvatarsRepo::new(store).upsert(&record)?;
        Ok(1)
    })
}

pub fn avatar_cache_upsert_many(
    db: &DatabaseService,
    entries: Vec<CacheEntityInput>,
) -> Result<u32, Error> {
    if entries.is_empty() {
        return Ok(0);
    }
    let mut records = Vec::with_capacity(entries.len());
    for entry in entries {
        match cache_entity_record_from_input(entry) {
            Ok(record) => records.push(record),
            Err(error) => {
                tracing::warn!("skipped malformed cache_avatar entity: {error}");
            }
        }
    }
    let written = records.len() as u32;
    db.with_store(|store| {
        AvatarsRepo::new(store).upsert_many(&records)?;
        Ok(written)
    })
}

pub fn avatar_cache_get(
    db: &DatabaseService,
    avatar_id: String,
) -> Result<Option<AvatarCacheOutput>, Error> {
    let avatar_id = normalize_text(avatar_id);
    if avatar_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| {
        Ok(AvatarsRepo::new(store)
            .get(&avatar_id)?
            .map(output_from_record))
    })
}

pub fn avatar_cache_find_by_file_id(
    db: &DatabaseService,
    file_id: &str,
) -> Result<Option<AvatarCacheOutput>, Error> {
    let file_id = normalize_text(file_id);
    if !file_id.starts_with("file_")
        || !file_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        return Ok(None);
    }
    db.with_store(|store| {
        let found = AvatarsRepo::new(store)
            .list()?
            .into_iter()
            .find(|a| a.image_url.contains(&file_id) || a.thumbnail_image_url.contains(&file_id))
            .map(output_from_record);
        Ok(found)
    })
}

pub fn avatar_cache_existing_ids(
    db: &DatabaseService,
    avatar_ids: &[String],
) -> Result<Vec<String>, Error> {
    let ids = avatar_ids
        .iter()
        .map(|id| normalize_text(id.clone()))
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        let mut found = Vec::new();
        for id in ids {
            if repo.get(&id)?.is_some() {
                found.push(id);
            }
        }
        Ok(found)
    })
}

pub fn avatar_cache_remove(db: &DatabaseService, avatar_id: String) -> Result<(), Error> {
    let avatar_id = normalize_text(avatar_id);
    if avatar_id.is_empty() {
        return Ok(());
    }
    db.with_store(|store| {
        AvatarsRepo::new(store).remove(&avatar_id)?;
        Ok(())
    })
}

pub fn avatar_history_list(
    db: &DatabaseService,
    user_id: String,
    limit: i64,
) -> Result<Vec<AvatarCacheOutput>, Error> {
    let user_id = normalize_text(user_id);
    normalize_user_table_prefix(&user_id)?;
    let max = if limit > 0 { limit as usize } else { 100 };

    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        let history = repo.list_history(&user_id)?;
        let mut out = Vec::new();
        for entry in history {
            if let Some(avatar) = repo.get(&entry.avatar_id)? {
                if avatar.author_id != user_id {
                    out.push(output_from_record(avatar));
                    if out.len() >= max {
                        break;
                    }
                }
            }
        }
        Ok(out)
    })
}

pub fn avatar_usage_ranking(
    db: &DatabaseService,
    user_id: String,
    limit: i64,
) -> Result<Vec<AvatarUsageRow>, Error> {
    let owner = normalize_text(user_id);
    normalize_user_table_prefix(&owner)?;
    let max = if limit > 0 { limit as usize } else { 10 };

    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        let mut history: Vec<_> = repo
            .list_history(&owner)?
            .into_iter()
            .filter(|h| h.time_ms > 0)
            .collect();
        history.sort_by(|a, b| b.time_ms.cmp(&a.time_ms));
        history.truncate(max);

        let mut out = Vec::with_capacity(history.len());
        for h in history {
            let avatar = repo.get(&h.avatar_id)?;
            out.push(AvatarUsageRow {
                avatar_id: h.avatar_id,
                name: avatar.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
                thumbnail_image_url: avatar
                    .as_ref()
                    .map(|a| a.thumbnail_image_url.clone())
                    .unwrap_or_default(),
                image_url: avatar
                    .as_ref()
                    .map(|a| a.image_url.clone())
                    .unwrap_or_default(),
                time_spent: h.time_ms,
            });
        }
        Ok(out)
    })
}

pub fn avatar_wear_segments(
    db: &DatabaseService,
    user_id: String,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<AvatarWearSegment>, Error> {
    if to_ms <= from_ms {
        return Ok(Vec::new());
    }
    let owner = normalize_text(user_id);
    normalize_user_table_prefix(&owner)?;
    let from_iso = activity_iso_from_ms(from_ms);
    let to_iso = activity_iso_from_ms(to_ms);

    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        let mut logs: Vec<AvatarWearLogRecord> = store
            .scan_prefix_typed::<AvatarWearLogRecord>(
                Partition::Avatars,
                tagged_ts_prefix(AVATAR_TAG_WEAR, &owner),
            )?
            .into_iter()
            .map(|(_, v)| v)
            .filter(|log| {
                log.started_at.as_str() < to_iso.as_str()
                    && log.ended_at.as_str() > from_iso.as_str()
            })
            .collect();
        logs.sort_by(|a, b| {
            a.started_at
                .cmp(&b.started_at)
                .then_with(|| a.seq.cmp(&b.seq))
        });

        let mut cache: BTreeMap<String, Option<CacheEntityRecord>> = BTreeMap::new();
        let mut segments: Vec<AvatarWearSegment> = Vec::new();
        for log in logs {
            let (Some(started_ms), Some(ended_ms)) = (
                parse_activity_time_ms(&log.started_at),
                parse_activity_time_ms(&log.ended_at),
            ) else {
                continue;
            };
            let started_at_ms = started_ms.max(from_ms);
            let ended_at_ms = ended_ms.min(to_ms);
            if ended_at_ms <= started_at_ms {
                continue;
            }
            if let Some(last) = segments.last_mut() {
                if last.avatar_id == log.avatar_id {
                    last.ended_at_ms = last.ended_at_ms.max(ended_at_ms);
                    continue;
                }
            }
            let avatar = match cache.get(&log.avatar_id) {
                Some(a) => a.clone(),
                None => {
                    let found = repo.get(&log.avatar_id)?;
                    cache.insert(log.avatar_id.clone(), found.clone());
                    found
                }
            };
            segments.push(AvatarWearSegment {
                avatar_id: log.avatar_id,
                name: avatar.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
                thumbnail_image_url: avatar
                    .as_ref()
                    .map(|a| a.thumbnail_image_url.clone())
                    .unwrap_or_default(),
                image_url: avatar
                    .as_ref()
                    .map(|a| a.image_url.clone())
                    .unwrap_or_default(),
                started_at_ms,
                ended_at_ms,
            });
        }
        Ok(segments)
    })
}

pub fn avatar_time_spent_get(
    db: &DatabaseService,
    user_id: String,
    avatar_id: String,
) -> Result<AvatarTimeSpentOutput, Error> {
    let owner = normalize_text(user_id);
    normalize_user_table_prefix(&owner)?;
    let avatar_id = normalize_text(avatar_id);
    if avatar_id.is_empty() {
        return Ok(AvatarTimeSpentOutput {
            avatar_id,
            time_spent: 0,
        });
    }
    db.with_store(|store| {
        let time_spent = store
            .get_typed::<AvatarHistoryRecord>(
                Partition::Avatars,
                tagged_entity_key(AVATAR_TAG_HISTORY, &owner, &avatar_id),
            )?
            .map(|r| r.time_ms)
            .unwrap_or(0);
        Ok(AvatarTimeSpentOutput {
            avatar_id,
            time_spent,
        })
    })
}

pub fn avatar_time_spent_list(
    db: &DatabaseService,
    user_id: String,
) -> Result<Vec<AvatarTimeSpentOutput>, Error> {
    let owner = normalize_text(user_id);
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        Ok(AvatarsRepo::new(store)
            .list_history(&owner)?
            .into_iter()
            .map(|h| AvatarTimeSpentOutput {
                avatar_id: h.avatar_id,
                time_spent: h.time_ms,
            })
            .collect())
    })
}

pub fn avatar_history_clear(db: &DatabaseService, user_id: String) -> Result<(), Error> {
    let owner = normalize_text(user_id);
    normalize_user_table_prefix(&owner)?;
    db.with_store(|store| {
        store.delete_prefix(
            Partition::Avatars,
            vrcx_0_store_fjall::keys::tagged_entity_prefix(AVATAR_TAG_HISTORY, &owner),
        )?;
        Ok(())
    })
}

pub fn avatar_tag_add(
    db: &DatabaseService,
    avatar_id: String,
    tag: Value,
    color: Value,
) -> Result<i64, Error> {
    let avatar_id = normalize_text(avatar_id);
    let tag = value_to_tag_string(&tag);
    let color = value_to_opt_color(&color);
    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        if repo.get_tags(&avatar_id)?.iter().any(|t| t.tag == tag) {
            return Ok(0);
        }
        repo.set_tag(&AvatarTagRecord {
            avatar_id,
            tag,
            color,
        })?;
        Ok(1)
    })
}

pub fn avatar_tags_get(
    db: &DatabaseService,
    avatar_id: String,
) -> Result<Vec<AvatarTagOutput>, Error> {
    let avatar_id = normalize_text(avatar_id);
    db.with_store(|store| {
        Ok(AvatarsRepo::new(store)
            .get_tags(&avatar_id)?
            .into_iter()
            .map(|t| AvatarTagOutput {
                avatar_id: t.avatar_id,
                tag: t.tag,
                color: opt_color_to_value(t.color),
            })
            .collect())
    })
}

pub fn avatar_tags_list(db: &DatabaseService) -> Result<Vec<AvatarTagOutput>, Error> {
    db.with_store(|store| {
        Ok(AvatarsRepo::new(store)
            .list_all_tags()?
            .into_iter()
            .map(|t| AvatarTagOutput {
                avatar_id: t.avatar_id,
                tag: t.tag,
                color: opt_color_to_value(t.color),
            })
            .collect())
    })
}

pub fn avatar_tags_distinct(db: &DatabaseService) -> Result<Vec<String>, Error> {
    db.with_store(|store| {
        Ok(AvatarsRepo::new(store)
            .distinct_tags()?
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect())
    })
}

pub fn avatar_tag_update_color(
    db: &DatabaseService,
    avatar_id: String,
    tag: Value,
    color: Value,
) -> Result<i64, Error> {
    let avatar_id = normalize_text(avatar_id);
    let tag = value_to_tag_string(&tag);
    let color = value_to_opt_color(&color);
    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        if !repo.get_tags(&avatar_id)?.iter().any(|t| t.tag == tag) {
            return Ok(0);
        }
        repo.set_tag(&AvatarTagRecord {
            avatar_id,
            tag,
            color,
        })?;
        Ok(1)
    })
}

pub fn avatar_tag_remove(
    db: &DatabaseService,
    avatar_id: String,
    tag: Value,
) -> Result<i64, Error> {
    let avatar_id = normalize_text(avatar_id);
    let tag = value_to_tag_string(&tag);
    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        if !repo.get_tags(&avatar_id)?.iter().any(|t| t.tag == tag) {
            return Ok(0);
        }
        repo.remove_tag(&avatar_id, &tag)?;
        Ok(1)
    })
}

pub fn avatar_tags_remove_all(db: &DatabaseService, avatar_id: String) -> Result<i64, Error> {
    let avatar_id = normalize_text(avatar_id);
    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        let tags = repo.get_tags(&avatar_id)?;
        let count = tags.len() as i64;
        for t in tags {
            repo.remove_tag(&avatar_id, &t.tag)?;
        }
        Ok(count)
    })
}

pub fn avatar_tags_replace(
    db: &DatabaseService,
    avatar_id: String,
    entries: Vec<AvatarTagInput>,
) -> Result<(), Error> {
    let avatar_id = normalize_text(avatar_id);
    if avatar_id.is_empty() {
        return Ok(());
    }
    let entries = entries
        .into_iter()
        .filter_map(normalize_avatar_tag_entry)
        .collect::<Vec<_>>();

    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        for existing in repo.get_tags(&avatar_id)? {
            repo.remove_tag(&avatar_id, &existing.tag)?;
        }
        for (tag, color) in entries {
            repo.set_tag(&AvatarTagRecord {
                avatar_id: avatar_id.clone(),
                tag,
                color: value_to_opt_color(&color),
            })?;
        }
        Ok(())
    })
}

pub fn avatar_tags_patch(
    db: &DatabaseService,
    avatar_id: String,
    patch: AvatarTagsPatchInput,
) -> Result<(), Error> {
    let avatar_id = normalize_text(avatar_id);
    if avatar_id.is_empty() {
        return Ok(());
    }
    let previous_entries = normalize_avatar_tag_map(patch.previous_entries);
    let next_entries = normalize_avatar_tag_map(patch.next_entries);

    db.with_store(|store| {
        let repo = AvatarsRepo::new(store);
        let existing_map: BTreeMap<String, Option<String>> = repo
            .get_tags(&avatar_id)?
            .into_iter()
            .map(|t| (t.tag, t.color))
            .collect();
        for tag in previous_entries.keys() {
            if !next_entries.contains_key(tag) {
                repo.remove_tag(&avatar_id, tag)?;
            }
        }
        for (tag, color) in &next_entries {
            match previous_entries.get(tag) {
                None => {
                    if !existing_map.contains_key(tag) {
                        repo.set_tag(&AvatarTagRecord {
                            avatar_id: avatar_id.clone(),
                            tag: tag.clone(),
                            color: value_to_opt_color(color),
                        })?;
                    }
                }
                Some(previous_color) if nullish_color(previous_color) != nullish_color(color) => {
                    if existing_map.contains_key(tag) {
                        repo.set_tag(&AvatarTagRecord {
                            avatar_id: avatar_id.clone(),
                            tag: tag.clone(),
                            color: value_to_opt_color(color),
                        })?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    })
}

pub(crate) fn normalize_avatar_tag_entry(entry: AvatarTagInput) -> Option<(String, Value)> {
    let tag = normalize_text(entry.tag);
    if tag.is_empty() {
        return None;
    }
    Some((tag, entry.color))
}

pub(crate) fn normalize_avatar_tag_map(
    entries: Vec<AvatarTagInput>,
) -> BTreeMap<String, Value> {
    entries
        .into_iter()
        .filter_map(normalize_avatar_tag_entry)
        .collect()
}

pub(crate) fn nullish_color(value: &Value) -> Option<Value> {
    if value.is_null() {
        None
    } else {
        Some(value.clone())
    }
}

pub(crate) fn upsert_avatar_history(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &AvatarHistoryUpsert,
) -> Result<u64, Error> {
    let avatar_id = normalize_text(&entry.avatar_id);
    if avatar_id.is_empty() {
        return Ok(0);
    }
    let key = tagged_entity_key(AVATAR_TAG_HISTORY, owner, &avatar_id);
    let existing = store.get_typed::<AvatarHistoryRecord>(Partition::Avatars, &key)?;
    let record = AvatarHistoryRecord {
        avatar_id,
        created_at: entry.created_at.clone(),
        time_ms: existing.map(|r| r.time_ms).unwrap_or(0),
    };
    batch.put_typed(Partition::Avatars, key, &record)?;
    Ok(1)
}

pub(crate) fn upsert_avatar_time_spent(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &AvatarTimeSpentUpsert,
) -> Result<u64, Error> {
    let avatar_id = normalize_text(&entry.avatar_id);
    if avatar_id.is_empty() || entry.ended_at_ms <= entry.started_at_ms {
        return Ok(0);
    }
    if entry.time_spent > 0 {
        let hkey = tagged_entity_key(AVATAR_TAG_HISTORY, owner, &avatar_id);
        let existing = store.get_typed::<AvatarHistoryRecord>(Partition::Avatars, &hkey)?;
        let record = match existing {
            Some(mut rec) => {
                rec.time_ms += entry.time_spent;
                rec
            }
            None => AvatarHistoryRecord {
                avatar_id: avatar_id.clone(),
                created_at: entry.created_at.clone(),
                time_ms: entry.time_spent,
            },
        };
        batch.put_typed(Partition::Avatars, hkey, &record)?;
    }

    let started_at = activity_iso_from_ms(entry.started_at_ms);
    let ended_at = activity_iso_from_ms(entry.ended_at_ms);
    let time_ms = entry.ended_at_ms - entry.started_at_ms;
    let ended_at_ms = parse_iso_to_ms(&ended_at);
    let started_at_ms = parse_iso_to_ms(&started_at);

    // Match existing wear log entry with same (avatar_id, started_at) and replace in place.
    let prefix = tagged_ts_prefix(AVATAR_TAG_WEAR, owner);
    let existing = store
        .scan_prefix_typed::<AvatarWearLogRecord>(Partition::Avatars, prefix)?
        .into_iter()
        .find(|(_, r)| r.avatar_id == avatar_id && r.started_at == started_at);

    if let Some((old_key, mut rec)) = existing {
        batch.delete(Partition::Avatars, old_key)?;
        rec.ended_at = ended_at;
        rec.ended_at_ms = ended_at_ms;
        rec.time_ms = time_ms;
        let new_key = tagged_ts_key(AVATAR_TAG_WEAR, owner, rec.ended_at_ms, rec.seq);
        batch.put_typed(Partition::Avatars, new_key, &rec)?;
        return Ok(1);
    }

    let seq = store.next_live_seq()?;
    let rec = AvatarWearLogRecord {
        seq,
        avatar_id,
        started_at,
        started_at_ms,
        ended_at,
        ended_at_ms,
        time_ms,
    };
    let key = tagged_ts_key(AVATAR_TAG_WEAR, owner, rec.ended_at_ms, rec.seq);
    batch.put_typed(Partition::Avatars, key, &rec)?;
    Ok(1)
}
