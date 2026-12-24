pub use vrcx_0_contracts::WorldSummaryOutput;
use vrcx_0_store_fjall::repos::{CacheEntityRecord, WorldsRepo};
use vrcx_0_store_fjall::Partition;

use crate::cache_entities::{cache_entity_record_from_input, CacheEntityInput};
use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::Error;

pub fn world_cache_upsert(db: &DatabaseService, entry: CacheEntityInput) -> Result<i64, Error> {
    let record = cache_entity_record_from_input(entry)?;
    db.with_store(|store| {
        WorldsRepo::new(store).upsert(&record)?;
        Ok(1)
    })
}

pub fn world_cache_upsert_many(
    db: &DatabaseService,
    entries: Vec<CacheEntityInput>,
) -> Result<u32, Error> {
    if entries.is_empty() {
        return Ok(0);
    }
    let mut records = Vec::with_capacity(entries.len());
    for entry in entries {
        match cache_entity_record_from_input(entry) {
            Ok(rec) => records.push(rec),
            Err(error) => {
                tracing::warn!("skipped malformed cache_world entity: {error}");
            }
        }
    }
    let written = records.len() as u32;
    db.with_store(|store| {
        WorldsRepo::new(store).upsert_many(&records)?;
        Ok(written)
    })
}

pub fn world_cache_get(
    db: &DatabaseService,
    world_id: String,
) -> Result<Option<WorldSummaryOutput>, Error> {
    let world_id = normalize_text(world_id);
    if world_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| {
        Ok(WorldsRepo::new(store)
            .get(&world_id)?
            .map(world_summary_from_record))
    })
}

pub fn world_cache_search(
    db: &DatabaseService,
    query: impl AsRef<str>,
    limit: i64,
) -> Result<Vec<WorldSummaryOutput>, Error> {
    let query = normalize_text(query);
    let limit = limit.clamp(0, 50) as usize;
    if query.is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    let needle = query.to_lowercase();
    db.with_store(|store| {
        let rows = store.scan_prefix_typed::<CacheEntityRecord>(Partition::Worlds, b"")?;
        let mut matches: Vec<(bool, String, CacheEntityRecord)> = rows
            .into_iter()
            .filter_map(|(_, world)| {
                let lower = world.name.to_lowercase();
                let pos = lower.find(&needle)?;
                Some((pos == 0, lower, world))
            })
            .collect();
        matches.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.id.cmp(&b.2.id))
        });
        matches.truncate(limit);
        Ok(matches
            .into_iter()
            .map(|(_, _, world)| world_summary_from_record(world))
            .collect())
    })
}

pub fn world_cache_get_many(
    db: &DatabaseService,
    world_ids: &[String],
) -> Result<Vec<WorldSummaryOutput>, Error> {
    let world_ids: Vec<String> = world_ids
        .iter()
        .map(normalize_text)
        .filter(|id| !id.is_empty())
        .collect();
    if world_ids.is_empty() {
        return Ok(Vec::new());
    }
    db.with_store(|store| {
        let repo = WorldsRepo::new(store);
        let mut out = Vec::with_capacity(world_ids.len());
        for id in &world_ids {
            if let Some(world) = repo.get(id)? {
                out.push(world_summary_from_record(world));
            }
        }
        Ok(out)
    })
}

pub(crate) fn world_summary_from_record(record: CacheEntityRecord) -> WorldSummaryOutput {
    WorldSummaryOutput {
        id: record.id,
        author_id: record.author_id,
        author_name: record.author_name,
        created_at: record.created_at.into(),
        description: record.description,
        image_url: record.image_url,
        name: record.name,
        release_status: record.release_status.into(),
        thumbnail_image_url: record.thumbnail_image_url,
        updated_at: record.updated_at.into(),
        version: record.version,
    }
}

#[cfg(test)]
mod tests;
