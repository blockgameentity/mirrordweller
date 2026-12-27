//! What one user keeps: moderation, notes, avatars, the mutual graph and activity.

use super::source::{split_prefixed, table_tag, SourceRow};
use crate::keys::{migrated_seq, parse_iso_to_ms};
use crate::partition::Partition;
use crate::repos::activity::{
    ActivityBucketCacheRecord, ActivityPageCacheRecord, ActivitySessionRecord,
    ActivitySyncStateRecord,
};
use crate::repos::cache_entities::{
    AvatarHistoryRecord, AvatarWearLogRecord, MutualGraphMetaRecord, MutualGraphRepo,
    ProfileBioRecord,
};
use crate::repos::local_moderation::LocalModerationRecord;
use crate::repos::memos::UserNoteRecord;
use crate::store::{Result, WriteBatch};

/// Writes the row if its table is something one user keeps, and says whether it was.
pub(super) fn import_kept(source: &SourceRow<'_>, batch: &mut WriteBatch<'_>) -> Result<bool> {
    let SourceRow { store, owners, cols, row, rowid, lower } = *source;

    if let Some(prefix) = split_prefixed(lower, "_moderation") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = LocalModerationRecord {
            user_id: cols.text(row, "user_id"),
            updated_at: cols.text(row, "updated_at"),
            display_name: cols.text(row, "display_name"),
            block: cols.bool(row, "block"),
            mute: cols.bool(row, "mute"),
        };
        batch.put_typed(
            Partition::LocalModeration,
            crate::keys::entity_key(&owner, &rec.user_id),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_notes") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = UserNoteRecord {
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            note: cols.text(row, "note"),
            created_at: cols.text(row, "created_at"),
        };
        batch.put_typed(
            Partition::Memos,
            crate::keys::tagged_entity_key(b'n', &owner, &rec.user_id),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_profile_bio") {
        let owner = owners.owner_for_prefix(prefix);
        let bio_links_raw = cols.text(row, "bio_links");
        let bio_links: Vec<String> =
            serde_json::from_str(&bio_links_raw).unwrap_or_default();
        let rec = ProfileBioRecord {
            user_id: cols.text(row, "user_id"),
            bio: cols.text(row, "bio"),
            bio_links,
            checked_at: cols.text(row, "checked_at"),
        };
        batch.put_typed(
            Partition::ProfileBio,
            crate::keys::entity_key(&owner, &rec.user_id),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_avatar_history") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = AvatarHistoryRecord {
            avatar_id: cols.text(row, "avatar_id"),
            created_at: cols.text(row, "created_at"),
            time_ms: cols.i64(row, "time"),
        };
        batch.put_typed(
            Partition::Avatars,
            crate::keys::tagged_entity_key(b'h', &owner, &rec.avatar_id),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_avatar_wear_log") {
        let owner = owners.owner_for_prefix(prefix);
        let started_at = cols.text(row, "started_at");
        let ended_at = cols.text(row, "ended_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = AvatarWearLogRecord {
            seq: migrated_seq(table_tag::AVATAR_WEAR_LOG, id_val),
            avatar_id: cols.text(row, "avatar_id"),
            started_at_ms: parse_iso_to_ms(&started_at),
            started_at,
            ended_at_ms: parse_iso_to_ms(&ended_at),
            ended_at,
            time_ms: cols.i64(row, "time"),
        };
        let key =
            crate::keys::tagged_ts_key(b'w', &owner, rec.ended_at_ms, rec.seq);
        batch.put_typed(Partition::Avatars, key, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_mutual_graph_friends") {
        let owner = owners.owner_for_prefix(prefix);
        MutualGraphRepo::new(store).add_friend(&owner, &cols.text(row, "friend_id"))?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_mutual_graph_links") {
        let owner = owners.owner_for_prefix(prefix);
        batch.put_bytes(
            Partition::MutualGraph,
            crate::keys::composite_key(
                b'l',
                &owner,
                &cols.text(row, "friend_id"),
                &cols.text(row, "mutual_id"),
            ),
            &[],
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_mutual_graph_meta") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = MutualGraphMetaRecord {
            friend_id: cols.text(row, "friend_id"),
            last_fetched_at: cols.text(row, "last_fetched_at"),
            opted_out: cols.bool(row, "opted_out"),
            total_count: cols.opt_i64(row, "total_count"),
        };
        batch.put_typed(
            Partition::MutualGraph,
            crate::keys::tagged_entity_key(b'm', &owner, &rec.friend_id),
            &rec,
        )?;
        return Ok(true);
    }
    Ok(false)
}

/// Writes the row if its table is one user's activity, and says whether it was.
pub(super) fn import_activity(source: &SourceRow<'_>, batch: &mut WriteBatch<'_>) -> Result<bool> {
    let SourceRow { owners, cols, row, rowid, lower, .. } = *source;

    if let Some(prefix) = split_prefixed(lower, "_activity_sync_state_v2") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = ActivitySyncStateRecord {
            user_id: cols.text(row, "user_id"),
            updated_at: cols.text(row, "updated_at"),
            is_self: cols.bool(row, "is_self"),
            source_last_created_at: cols.text(row, "source_last_created_at"),
            pending_session_start_at: cols.opt_i64(row, "pending_session_start_at"),
            cached_range_days: cols.i64(row, "cached_range_days"),
        };
        batch.put_typed(
            Partition::Activity,
            crate::keys::tagged_entity_key(b's', &owner, &rec.user_id),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_activity_sessions_v2") {
        let owner = owners.owner_for_prefix(prefix);
        let sid = cols.opt_i64(row, "session_id").unwrap_or(rowid);
        let start_at = cols.i64(row, "start_at");
        let rec = ActivitySessionRecord {
            session_id: migrated_seq(table_tag::ACTIVITY_SESSION, sid),
            user_id: cols.text(row, "user_id"),
            start_at,
            end_at: cols.i64(row, "end_at"),
            is_open_tail: cols.bool(row, "is_open_tail"),
            source_revision: cols.text(row, "source_revision"),
        };
        let key = crate::keys::tagged_ts_key(
            b'e',
            &owner,
            start_at.max(0) as u64,
            rec.session_id,
        );
        batch.put_typed(Partition::Activity, key, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_activity_bucket_cache_v2") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = ActivityBucketCacheRecord {
            user_id: cols.text(row, "user_id"),
            target_user_id: cols.text(row, "target_user_id"),
            range_days: cols.i64(row, "range_days"),
            view_kind: cols.text(row, "view_kind"),
            exclude_key: cols.text(row, "exclude_key"),
            bucket_version: cols.i64(row, "bucket_version"),
            raw_buckets_json: cols.text(row, "raw_buckets_json"),
            normalized_buckets_json: cols.text(row, "normalized_buckets_json"),
            built_from_cursor: cols.text(row, "built_from_cursor"),
            summary_json: cols.text(row, "summary_json"),
            built_at: cols.text(row, "built_at"),
        };
        let comp = format!(
            "{}|{}|{}|{}|{}",
            rec.user_id, rec.target_user_id, rec.range_days, rec.view_kind, rec.exclude_key
        );
        batch.put_typed(
            Partition::Activity,
            crate::keys::tagged_entity_key(b'b', &owner, &comp),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_activity_page_cache") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = ActivityPageCacheRecord {
            user_id: cols.text(row, "user_id"),
            range_days: cols.i64(row, "range_days"),
            payload_version: cols.i64(row, "payload_version"),
            built_from_cursor: cols.text(row, "built_from_cursor"),
            payload_json: cols.text(row, "payload_json"),
            built_at: cols.text(row, "built_at"),
        };
        let key = crate::keys::composite_key(
            b'p',
            &owner,
            &rec.user_id,
            &rec.range_days.to_string(),
        );
        batch.put_typed(Partition::Activity, key, &rec)?;
        return Ok(true);
    }
    Ok(false)
}
