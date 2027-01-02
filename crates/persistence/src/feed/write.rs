use vrcx_0_contracts::feed_live::FeedLiveEntry;
use vrcx_0_store_fjall::keys::{parse_iso_to_ms, secondary_ts_key, tagged_ts_range, tags};
use vrcx_0_store_fjall::{FeedKind, FeedRecord, FeedRepo, FjallStore, Partition, WriteBatch};

use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

pub fn feed_avatar_purge(
    db: &DatabaseService,
    user_id: String,
    cutoff_date: Option<String>,
) -> Result<i64, Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let cutoff_ms = cutoff_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_iso_to_ms);

    db.with_store(|store| {
        let range = tagged_ts_range(tags::PRIMARY, &owner, None, None);
        let rows = store.scan_range_typed::<FeedRecord, _, _>(Partition::Feed, range, None)?;
        let mut batch = store.batch();
        let mut deleted = 0i64;
        for (pk, rec) in rows {
            if rec.effective_kind() != FeedKind::Avatar {
                continue;
            }
            if let Some(cutoff) = cutoff_ms {
                if rec.created_at_ms >= cutoff {
                    continue;
                }
            }
            batch.delete(Partition::Feed, pk)?;
            if !rec.user_id.trim().is_empty() {
                batch.delete(
                    Partition::Feed,
                    secondary_ts_key(
                        tags::IDX_USER,
                        &owner,
                        &rec.user_id,
                        rec.created_at_ms,
                        rec.seq,
                    ),
                )?;
            }
            batch.delete(
                Partition::Feed,
                secondary_ts_key(
                    tags::IDX_KIND,
                    &owner,
                    FeedKind::Avatar.as_str(),
                    rec.created_at_ms,
                    rec.seq,
                ),
            )?;
            deleted += 1;
        }
        if deleted > 0 {
            batch.commit()?;
        }
        Ok(deleted)
    })
}

pub(crate) fn insert_feed_entry(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &FeedLiveEntry,
) -> Result<u64, Error> {
    let mut rec = match entry {
        FeedLiveEntry::Gps {
            created_at,
            user_id,
            display_name,
            location,
            world_name,
            previous_location,
            time,
            group_name,
            ..
        } => FeedRecord {
            kind: Some(FeedKind::Gps),
            created_at: created_at.clone(),
            user_id: user_id.clone(),
            display_name: display_name.clone(),
            location: location.clone(),
            world_name: world_name.clone(),
            previous_location: previous_location.clone(),
            time_ms: *time,
            group_name: group_name.clone(),
            ..FeedRecord::default()
        },
        FeedLiveEntry::Online {
            created_at,
            user_id,
            display_name,
            location,
            world_name,
            group_name,
            time,
            ..
        }
        | FeedLiveEntry::Offline {
            created_at,
            user_id,
            display_name,
            location,
            world_name,
            group_name,
            time,
            ..
        } => FeedRecord {
            kind: Some(FeedKind::OnlineOffline),
            created_at: created_at.clone(),
            user_id: user_id.clone(),
            display_name: display_name.clone(),
            event_type: entry.entry_type().to_owned(),
            location: location.clone(),
            world_name: world_name.clone(),
            time_ms: time.unwrap_or(0),
            group_name: group_name.clone(),
            ..FeedRecord::default()
        },
        FeedLiveEntry::Status {
            created_at,
            user_id,
            display_name,
            status,
            status_description,
            previous_status,
            previous_status_description,
            ..
        } => FeedRecord {
            kind: Some(FeedKind::Status),
            created_at: created_at.clone(),
            user_id: user_id.clone(),
            display_name: display_name.clone(),
            status: status.clone(),
            status_description: status_description.clone(),
            previous_status: previous_status.clone(),
            previous_status_description: previous_status_description.clone(),
            ..FeedRecord::default()
        },
        FeedLiveEntry::Bio {
            created_at,
            user_id,
            display_name,
            bio,
            previous_bio,
            ..
        } => FeedRecord {
            kind: Some(FeedKind::Bio),
            created_at: created_at.clone(),
            user_id: user_id.clone(),
            display_name: display_name.clone(),
            bio: bio.clone(),
            previous_bio: previous_bio.clone(),
            ..FeedRecord::default()
        },
        FeedLiveEntry::Avatar {
            created_at,
            user_id,
            display_name,
            owner_id,
            avatar_name,
            current_avatar_image_url,
            previous_current_avatar_image_url,
            ..
        } => FeedRecord {
            kind: Some(FeedKind::Avatar),
            created_at: created_at.clone(),
            user_id: user_id.clone(),
            display_name: display_name.clone(),
            owner_id: owner_id.clone(),
            avatar_name: avatar_name.clone(),
            avatar_image_url: current_avatar_image_url.clone(),
            previous_avatar_image_url: previous_current_avatar_image_url.clone(),
            ..FeedRecord::default()
        },
        FeedLiveEntry::DisplayName { .. }
        | FeedLiveEntry::TrustLevel { .. }
        | FeedLiveEntry::Friend { .. }
        | FeedLiveEntry::Unfriend { .. } => return Ok(0),
        FeedLiveEntry::OnPlayerJoining { .. } | FeedLiveEntry::InstanceClosed { .. } => {
            return Err(Error::InvalidData(format!(
                "Unknown realtime feed entry type: {}",
                entry.entry_type()
            )));
        }
    };
    rec.created_at_ms = parse_iso_to_ms(&rec.created_at);
    rec.seq = store.next_live_seq()?;
    FeedRepo::new(store).write_to_batch(batch, owner, &rec)?;
    Ok(1)
}
