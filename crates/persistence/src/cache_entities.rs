pub use vrcx_0_contracts::CacheEntityInput;
use vrcx_0_store_fjall::repos::CacheEntityRecord;

use crate::common::now_iso;
use crate::Error;

pub(crate) fn cache_entity_record_from_input(
    entry: CacheEntityInput,
) -> Result<CacheEntityRecord, Error> {
    let id = entry
        .id
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| Error::InvalidData("Cache entity id must be a non-empty string.".into()))?
        .to_owned();
    Ok(CacheEntityRecord {
        id,
        added_at: now_iso(),
        author_id: entry.author_id.as_str().unwrap_or_default().to_owned(),
        author_name: entry.author_name.as_str().unwrap_or_default().to_owned(),
        created_at: entry.created_at.as_str().unwrap_or_default().to_owned(),
        description: entry.description.as_str().unwrap_or_default().to_owned(),
        image_url: entry.image_url.as_str().unwrap_or_default().to_owned(),
        name: entry.name.as_str().unwrap_or_default().to_owned(),
        release_status: entry.release_status.as_str().unwrap_or_default().to_owned(),
        thumbnail_image_url: entry
            .thumbnail_image_url
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        updated_at: entry.updated_at.as_str().unwrap_or_default().to_owned(),
        version: entry.version.as_i64().unwrap_or(0),
    })
}
