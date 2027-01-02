//! What happened to one user, row by row: feed, friend log and notifications.

use super::source::{split_prefixed, table_tag, SourceRow};
use crate::keys::{migrated_seq, parse_iso_to_ms};
use crate::partition::Partition;
use crate::repos::cache_entities::{FriendCurrentRecord, FriendLogEventRecord, FriendsRepo};
use crate::repos::feed::{FeedKind, FeedRecord, FeedRepo};
use crate::repos::notifications::{NotificationRecord, NotificationVersion, NotificationsRepo};
use crate::store::{Result, WriteBatch};

/// Writes the row if its table is one user's feed, and says whether it was.
pub(super) fn import_feed(source: &SourceRow<'_>, batch: &mut WriteBatch<'_>) -> Result<bool> {
    let SourceRow {
        store,
        owners,
        cols,
        row,
        rowid,
        lower,
    } = *source;
    let feed_repo = FeedRepo::new(store);

    if let Some(prefix) = split_prefixed(lower, "_feed_gps") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FeedRecord {
            seq: migrated_seq(table_tag::FEED_GPS, id_val),
            kind: Some(FeedKind::Gps),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            location: cols.text(row, "location"),
            previous_location: cols.text(row, "previous_location"),
            world_name: cols.text(row, "world_name"),
            time_ms: cols.i64(row, "time"),
            group_name: cols.text(row, "group_name"),
            ..FeedRecord::default()
        };
        feed_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_feed_status") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FeedRecord {
            seq: migrated_seq(table_tag::FEED_STATUS, id_val),
            kind: Some(FeedKind::Status),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            status: cols.text(row, "status"),
            status_description: cols.text(row, "status_description"),
            previous_status: cols.text(row, "previous_status"),
            previous_status_description: cols.text(row, "previous_status_description"),
            ..FeedRecord::default()
        };
        feed_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_feed_bio") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FeedRecord {
            seq: migrated_seq(table_tag::FEED_BIO, id_val),
            kind: Some(FeedKind::Bio),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            bio: cols.text(row, "bio"),
            previous_bio: cols.text(row, "previous_bio"),
            ..FeedRecord::default()
        };
        feed_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_feed_avatar") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FeedRecord {
            seq: migrated_seq(table_tag::FEED_AVATAR, id_val),
            kind: Some(FeedKind::Avatar),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            owner_id: cols.text(row, "owner_id"),
            avatar_name: cols.text(row, "avatar_name"),
            avatar_image_url: cols.text(row, "current_avatar_image_url"),
            avatar_thumbnail_url: cols.text(row, "current_avatar_thumbnail_image_url"),
            previous_avatar_image_url: cols.text(row, "previous_current_avatar_image_url"),
            previous_avatar_thumbnail_url: cols
                .text(row, "previous_current_avatar_thumbnail_image_url"),
            ..FeedRecord::default()
        };
        feed_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_feed_online_offline") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FeedRecord {
            seq: migrated_seq(table_tag::FEED_ONLINE_OFFLINE, id_val),
            kind: Some(FeedKind::OnlineOffline),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            event_type: cols.text(row, "type"),
            location: cols.text(row, "location"),
            world_name: cols.text(row, "world_name"),
            time_ms: cols.i64(row, "time"),
            group_name: cols.text(row, "group_name"),
            ..FeedRecord::default()
        };
        feed_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_self_profile_log") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FeedRecord {
            seq: migrated_seq(table_tag::SELF_PROFILE_LOG, id_val),
            kind: Some(FeedKind::SelfProfile),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            user_id: owner.clone(),
            event_type: cols.text(row, "field"),
            bio: cols.text(row, "value"),
            previous_bio: cols.text(row, "previous_value"),
            ..FeedRecord::default()
        };
        feed_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    Ok(false)
}

/// Writes the row if its table is one user's friend log or notifications, and says whether it was.
pub(super) fn import_friends_and_notifications(
    source: &SourceRow<'_>,
    batch: &mut WriteBatch<'_>,
) -> Result<bool> {
    let SourceRow {
        store,
        owners,
        cols,
        row,
        rowid,
        lower,
    } = *source;
    let notif_repo = NotificationsRepo::new(store);
    let friends_repo = FriendsRepo::new(store);

    if let Some(prefix) = split_prefixed(lower, "_friend_log_current") {
        let owner = owners.owner_for_prefix(prefix);
        let rec = FriendCurrentRecord {
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            trust_level: cols.text(row, "trust_level"),
            friend_number: cols.i64(row, "friend_number"),
        };
        batch.put_typed(
            Partition::Friends,
            crate::keys::tagged_entity_key(b'c', &owner, &rec.user_id),
            &rec,
        )?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_friend_log_history") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = FriendLogEventRecord {
            seq: migrated_seq(table_tag::FRIEND_LOG_HISTORY, id_val),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            event_type: cols.text(row, "type"),
            user_id: cols.text(row, "user_id"),
            display_name: cols.text(row, "display_name"),
            previous_display_name: cols.text(row, "previous_display_name"),
            trust_level: cols.text(row, "trust_level"),
            previous_trust_level: cols.text(row, "previous_trust_level"),
            friend_number: cols.i64(row, "friend_number"),
        };
        friends_repo.write_history_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_notifications") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let expired = cols.bool(row, "expired");
        let seen = if cols.has("seen") {
            cols.bool(row, "seen")
        } else {
            expired
        };
        let rec = NotificationRecord {
            id: cols.text(row, "id"),
            version: Some(NotificationVersion::V1),
            seq: migrated_seq(table_tag::NOTIF_V1, rowid),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            notification_type: cols.text(row, "type"),
            sender_user_id: cols.text(row, "sender_user_id"),
            sender_username: cols.text(row, "sender_username"),
            receiver_user_id: cols.text(row, "receiver_user_id"),
            message: cols.text(row, "message"),
            world_id: cols.text(row, "world_id"),
            world_name: cols.text(row, "world_name"),
            image_url: cols.text(row, "image_url"),
            invite_message: cols.text(row, "invite_message"),
            request_message: cols.text(row, "request_message"),
            response_message: cols.text(row, "response_message"),
            location: cols.text(row, "location"),
            expired,
            seen,
            ..NotificationRecord::default()
        };
        notif_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_notifications_v2") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let rec = NotificationRecord {
            id: cols.text(row, "id"),
            version: Some(NotificationVersion::V2),
            seq: migrated_seq(table_tag::NOTIF_V2, rowid),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            updated_at: cols.text(row, "updated_at"),
            expires_at: cols.text(row, "expires_at"),
            notification_type: cols.text(row, "type"),
            link: cols.text(row, "link"),
            link_text: cols.text(row, "link_text"),
            message: cols.text(row, "message"),
            title: cols.text(row, "title"),
            image_url: cols.text(row, "image_url"),
            seen: cols.bool(row, "seen"),
            sender_user_id: cols.text(row, "sender_user_id"),
            sender_username: cols.text(row, "sender_username"),
            data_json: cols.text(row, "data"),
            responses_json: cols.text(row, "responses"),
            details_json: cols.text(row, "details"),
            ..NotificationRecord::default()
        };
        notif_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    if let Some(prefix) = split_prefixed(lower, "_app_notification_log") {
        let owner = owners.owner_for_prefix(prefix);
        let created_at = cols.text(row, "created_at");
        let rec = NotificationRecord {
            id: cols.text(row, "id"),
            version: Some(NotificationVersion::AppLog),
            seq: migrated_seq(table_tag::APP_NOTIF_LOG, rowid),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            notification_type: cols.text(row, "type"),
            subject_id: cols.text(row, "subject_id"),
            subject_name: cols.text(row, "subject_name"),
            image_url: cols.text(row, "image_url"),
            message_key: cols.text(row, "message_key"),
            message_params_json: cols.text(row, "message_params"),
            seen: true,
            ..NotificationRecord::default()
        };
        notif_repo.write_to_batch(batch, &owner, &rec)?;
        return Ok(true);
    }
    Ok(false)
}
