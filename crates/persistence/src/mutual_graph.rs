use std::collections::BTreeSet;

use vrcx_0_store_fjall::keys::{
    composite_key, composite_prefix, tagged_entity_key, tagged_entity_prefix,
};
use vrcx_0_store_fjall::{MutualGraphMetaRecord, MutualGraphRepo, Partition};

use crate::common::{normalize_text, now_iso};
use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;
pub use vrcx_0_contracts::mutual_graph::{
    MutualGraphLinkOutput, MutualGraphMetaInput, MutualGraphMetaOutput,
    MutualGraphSnapshotEntryInput, MutualGraphSnapshotOutput,
};

#[cfg(test)]
mod tests;

const MG_TAG_FRIEND: u8 = b'f';
const MG_TAG_LINK: u8 = b'l';
const MG_TAG_META: u8 = b'm';

pub fn mutual_graph_snapshot_get(
    db: &DatabaseService,
    user_id: String,
) -> Result<MutualGraphSnapshotOutput, Error> {
    let user_id = normalize_text(user_id);
    normalize_user_table_prefix(&user_id)?;

    db.with_store(|store| {
        let snap = MutualGraphRepo::new(store).snapshot(&user_id)?;
        let mut links = Vec::new();
        for (friend_id, mutual_ids) in snap.links {
            for mutual_id in mutual_ids {
                if !friend_id.is_empty() && !mutual_id.is_empty() {
                    links.push(MutualGraphLinkOutput {
                        friend_id: friend_id.clone(),
                        mutual_id,
                    });
                }
            }
        }
        let meta = snap
            .meta
            .into_iter()
            .filter(|m| !m.friend_id.is_empty())
            .map(|m| MutualGraphMetaOutput {
                friend_id: m.friend_id,
                last_fetched_at: m.last_fetched_at,
                opted_out: m.opted_out,
                total_count: m.total_count.and_then(|c| u32::try_from(c).ok()),
            })
            .collect();
        Ok(MutualGraphSnapshotOutput {
            friend_ids: snap.friends,
            links,
            meta,
        })
    })
}

pub fn mutual_graph_snapshot_commit(
    db: &DatabaseService,
    user_id: String,
    entries: Vec<MutualGraphSnapshotEntryInput>,
    meta_entries: Vec<MutualGraphMetaInput>,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let now = now_iso();

    db.with_store(|store| {
        let mut batch = store.batch();
        let old_meta = store.scan_prefix_raw(
            Partition::MutualGraph,
            tagged_entity_prefix(MG_TAG_META, &owner),
        )?;
        for (k, _) in old_meta {
            batch.delete(Partition::MutualGraph, k)?;
        }

        let mut opted_out_ids = BTreeSet::new();
        let mut next_meta: std::collections::BTreeMap<String, MutualGraphMetaRecord> =
            std::collections::BTreeMap::new();
        for entry in meta_entries {
            let friend_id = normalize_text(&entry.friend_id);
            if friend_id.is_empty() {
                continue;
            }
            let last_fetched_at = if entry.last_fetched_at.trim().is_empty() {
                now.clone()
            } else {
                entry.last_fetched_at
            };
            let prev_total = next_meta.get(&friend_id).and_then(|m| m.total_count);
            let total_count = entry
                .total_count
                .map(|c| i64::try_from(c).unwrap_or(i64::MAX))
                .or(prev_total);
            if entry.opted_out {
                opted_out_ids.insert(friend_id.clone());
            } else {
                opted_out_ids.remove(&friend_id);
            }
            next_meta.insert(
                friend_id.clone(),
                MutualGraphMetaRecord {
                    friend_id,
                    last_fetched_at,
                    opted_out: entry.opted_out,
                    total_count,
                },
            );
        }
        for (friend_id, record) in &next_meta {
            batch.put_typed(
                Partition::MutualGraph,
                tagged_entity_key(MG_TAG_META, &owner, friend_id),
                record,
            )?;
        }

        // Preserve links/friends for opted-out friends; delete others before replacing.
        let friend_prefix = tagged_entity_prefix(MG_TAG_FRIEND, &owner);
        for (k, _) in store.scan_prefix_raw(Partition::MutualGraph, &friend_prefix)? {
            let keep = k
                .strip_prefix(friend_prefix.as_slice())
                .and_then(|r| std::str::from_utf8(r).ok())
                .is_some_and(|fid| opted_out_ids.contains(fid));
            if !keep {
                batch.delete(Partition::MutualGraph, k)?;
            }
        }
        let link_prefix = tagged_entity_prefix(MG_TAG_LINK, &owner);
        for (k, _) in store.scan_prefix_raw(Partition::MutualGraph, &link_prefix)? {
            let keep = k
                .strip_prefix(link_prefix.as_slice())
                .and_then(|r| r.split(|&b| b == 0).next())
                .and_then(|fid| std::str::from_utf8(fid).ok())
                .is_some_and(|fid| opted_out_ids.contains(fid));
            if !keep {
                batch.delete(Partition::MutualGraph, k)?;
            }
        }

        for entry in entries {
            let friend_id = normalize_text(&entry.friend_id);
            if friend_id.is_empty() {
                continue;
            }
            for (k, _) in store.scan_prefix_raw(
                Partition::MutualGraph,
                composite_prefix(MG_TAG_LINK, &owner, &friend_id),
            )? {
                batch.delete(Partition::MutualGraph, k)?;
            }
            batch.put_bytes(
                Partition::MutualGraph,
                tagged_entity_key(MG_TAG_FRIEND, &owner, &friend_id),
                &[],
            )?;
            for mutual_id in entry.mutual_ids {
                let mutual_id = normalize_text(mutual_id);
                if !mutual_id.is_empty() {
                    batch.put_bytes(
                        Partition::MutualGraph,
                        composite_key(MG_TAG_LINK, &owner, &friend_id, &mutual_id),
                        &[],
                    )?;
                }
            }
        }

        batch.commit()?;
        Ok(())
    })
}

pub fn mutual_graph_friend_refresh_commit(
    db: &DatabaseService,
    user_id: String,
    friend_id: String,
    mutual_ids: Option<Vec<String>>,
    total_count: Option<usize>,
    opted_out: bool,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let friend_id = normalize_text(friend_id);
    if friend_id.is_empty() {
        return Ok(());
    }
    let now = now_iso();

    db.with_store(|store| {
        let mut batch = store.batch();
        if let Some(mutual_ids) = mutual_ids {
            batch.put_bytes(
                Partition::MutualGraph,
                tagged_entity_key(MG_TAG_FRIEND, &owner, &friend_id),
                &[],
            )?;
            for (k, _) in store.scan_prefix_raw(
                Partition::MutualGraph,
                composite_prefix(MG_TAG_LINK, &owner, &friend_id),
            )? {
                batch.delete(Partition::MutualGraph, k)?;
            }
            for mutual_id in mutual_ids {
                let mutual_id = normalize_text(mutual_id);
                if !mutual_id.is_empty() {
                    batch.put_bytes(
                        Partition::MutualGraph,
                        composite_key(MG_TAG_LINK, &owner, &friend_id, &mutual_id),
                        &[],
                    )?;
                }
            }
        }

        let meta_key = tagged_entity_key(MG_TAG_META, &owner, &friend_id);
        let prev_total = store
            .get_typed::<MutualGraphMetaRecord>(Partition::MutualGraph, &meta_key)?
            .and_then(|m| m.total_count);
        let meta = MutualGraphMetaRecord {
            friend_id,
            last_fetched_at: now,
            opted_out,
            total_count: total_count
                .map(|c| i64::try_from(c).unwrap_or(i64::MAX))
                .or(prev_total),
        };
        batch.put_typed(Partition::MutualGraph, meta_key, &meta)?;
        batch.commit()?;
        Ok(())
    })
}
