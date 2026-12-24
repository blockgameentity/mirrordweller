use std::collections::HashMap;

use vrcx_0_store_fjall::keys::tags;
use vrcx_0_store_fjall::Partition;

use crate::Error;

use super::service::directory_size_bytes;
use super::DatabaseService;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DatabaseScaleEstimate {
    pub db_bytes: u64,
    pub feed_rows: Option<i64>,
    pub friend_count: Option<i64>,
}

pub fn database_scale_estimate(db: &DatabaseService) -> Result<DatabaseScaleEstimate, Error> {
    let db_bytes = directory_size_bytes(db.fjall_path());
    let (feed_rows, friend_count) = db.with_store(|store| {
        let mut feed_by_owner: HashMap<String, i64> = HashMap::new();
        for (key, _) in store.scan_prefix_raw(Partition::Feed, [tags::PRIMARY, 0])? {
            if let Some(owner) = extract_owner_from_tagged_key(&key) {
                *feed_by_owner.entry(owner.to_owned()).or_insert(0) += 1;
            }
        }
        let feed_rows = feed_by_owner.into_values().max();

        let mut friends_by_owner: HashMap<String, i64> = HashMap::new();
        for (key, _) in store.scan_prefix_raw(Partition::Friends, [b'c', 0])? {
            if let Some(owner) = extract_owner_from_tagged_key(&key) {
                *friends_by_owner.entry(owner.to_owned()).or_insert(0) += 1;
            }
        }
        let friend_count = friends_by_owner.into_values().max();

        Ok((feed_rows, friend_count))
    })?;

    Ok(DatabaseScaleEstimate {
        db_bytes,
        feed_rows,
        friend_count,
    })
}

fn extract_owner_from_tagged_key(key: &[u8]) -> Option<&str> {
    if key.len() < 3 || key[1] != 0 {
        return None;
    }
    let rest = &key[2..];
    let end = rest.iter().position(|&b| b == 0)?;
    std::str::from_utf8(&rest[..end]).ok()
}
