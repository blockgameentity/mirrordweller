use std::collections::{HashMap, HashSet};

use vrcx_0_contracts::database_maintenance::{MaintenanceTableSizesOutput, UserTableContextOutput};
use vrcx_0_store_fjall::keys::{
    secondary_ts_prefix, tagged_ts_key, tagged_ts_prefix, tags, world_id_from_location,
};
use vrcx_0_store_fjall::{
    FeedKind, FeedRecord, FjallStore, FriendLogEventRecord, GameLogKind, GameLogRecord,
    GameLogRepo, NotificationRecord, NotificationsRepo, Partition,
};

use crate::common::normalize_text;
use crate::game_log::store_helpers::{remove_record_in_batch, scan_all_primary_owners, scan_kind};
use crate::game_log::{claim_legacy_ownership, ensure_game_log_tables};
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

use super::DatabaseService;

mod avatar_cleanup;
mod copresence_repair;
mod leave_location_repair;

pub use avatar_cleanup::avatar_auto_cleanup_run;
use copresence_repair::repair_zero_copresence_durations;
use leave_location_repair::repair_empty_leave_locations;

const FRIEND_TAG_HISTORY: u8 = b'h';

pub fn vacuum_after_secret_migration(db: &DatabaseService) -> Result<(), Error> {
    db.checkpoint_and_vacuum()
}

pub fn database_vacuum_if_fragmented(db: &DatabaseService) -> Result<bool, Error> {
    // Fjall manages LSM compaction automatically; no SQLite freelist vacuum applies.
    db.store()?;
    Ok(false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseMaintenanceTask {
    Vacuum,
    Optimize,
    UpdateTableForGroupNames,
    AddFriendLogFriendNumber,
    UpdateTableForAvatarHistory,
    AddLegacyPerformanceIndexes,
    AddV17GlobalPerformanceIndexes,
    AddNotificationPerformanceIndexes,
    CleanLegendFromFriendLog,
    FixGameLogTraveling,
    FixNegativeGPS,
    FixBrokenLeaveEntries,
    FixBrokenGroupInvites,
    FixBrokenNotifications,
    FixBrokenGroupChange,
    FixCancelFriendRequestTypo,
    FixBrokenGameLogDisplayNames,
    RepairZeroCopresenceDurations,
    RepairEmptyLeaveLocations,
    RepairExpiredNotificationsSeen,
    ImportUpstreamPrintFavorites,
    ImportUpstreamHmdNotificationSettings,
}

impl DatabaseMaintenanceTask {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vacuum => "vacuum",
            Self::Optimize => "optimize",
            Self::UpdateTableForGroupNames => "updateTableForGroupNames",
            Self::AddFriendLogFriendNumber => "addFriendLogFriendNumber",
            Self::UpdateTableForAvatarHistory => "updateTableForAvatarHistory",
            Self::AddLegacyPerformanceIndexes => "addLegacyPerformanceIndexes",
            Self::AddV17GlobalPerformanceIndexes => "addV17GlobalPerformanceIndexes",
            Self::AddNotificationPerformanceIndexes => "addNotificationPerformanceIndexes",
            Self::CleanLegendFromFriendLog => "cleanLegendFromFriendLog",
            Self::FixGameLogTraveling => "fixGameLogTraveling",
            Self::FixNegativeGPS => "fixNegativeGPS",
            Self::FixBrokenLeaveEntries => "fixBrokenLeaveEntries",
            Self::FixBrokenGroupInvites => "fixBrokenGroupInvites",
            Self::FixBrokenNotifications => "fixBrokenNotifications",
            Self::FixBrokenGroupChange => "fixBrokenGroupChange",
            Self::FixCancelFriendRequestTypo => "fixCancelFriendRequestTypo",
            Self::FixBrokenGameLogDisplayNames => "fixBrokenGameLogDisplayNames",
            Self::RepairZeroCopresenceDurations => "repairZeroCopresenceDurations",
            Self::RepairEmptyLeaveLocations => "repairEmptyLeaveLocations",
            Self::RepairExpiredNotificationsSeen => "repairExpiredNotificationsSeen",
            Self::ImportUpstreamPrintFavorites => "importUpstreamPrintFavorites",
            Self::ImportUpstreamHmdNotificationSettings => "importUpstreamHmdNotificationSettings",
        }
    }
}

pub fn user_tables_ensure(
    db: &DatabaseService,
    user_id: String,
) -> Result<UserTableContextOutput, Error> {
    let user_id = normalize_text(user_id);
    let user_prefix = normalize_user_table_prefix(&user_id)?;
    db.store()?;
    claim_legacy_ownership(db, &OwnerId::new(user_id.clone()))?;
    Ok(UserTableContextOutput {
        user_id,
        user_prefix,
    })
}

pub fn database_maintenance_run(
    db: &DatabaseService,
    task: DatabaseMaintenanceTask,
) -> Result<(), Error> {
    run_database_maintenance_task(db, task)
}

pub fn ensure_required_database_schema(db: &DatabaseService) -> Result<(), Error> {
    ensure_game_log_tables(db)
}

fn scan_owners_by_tag(
    store: &FjallStore,
    partition: Partition,
    tag: u8,
) -> Result<Vec<String>, Error> {
    let mut owners = HashSet::new();
    let prefix = [tag, 0u8];
    for (k, _) in store.scan_prefix_raw(partition, prefix)? {
        if let Some(rest) = k.strip_prefix(&prefix) {
            if let Some(pos) = rest.iter().position(|&b| b == 0u8) {
                if let Ok(owner) = std::str::from_utf8(&rest[..pos]) {
                    owners.insert(owner.to_owned());
                }
            }
        }
    }
    let mut list: Vec<String> = owners.into_iter().collect();
    list.sort();
    Ok(list)
}

fn rewrite_gamelog_record(
    store: &FjallStore,
    owner: &str,
    old: &GameLogRecord,
    new: &GameLogRecord,
) -> Result<(), Error> {
    let repo = GameLogRepo::new(store);
    let mut batch = store.batch();
    remove_record_in_batch(&mut batch, owner, old)?;
    repo.write_to_batch(&mut batch, owner, new)?;
    batch.commit()?;
    Ok(())
}

fn run_database_maintenance_task(
    db: &DatabaseService,
    task: DatabaseMaintenanceTask,
) -> Result<(), Error> {
    match task {
        DatabaseMaintenanceTask::Vacuum => {
            db.checkpoint_and_vacuum()?;
        }
        DatabaseMaintenanceTask::Optimize => {
            db.with_store(|store| {
                store.flush(false)?;
                Ok(())
            })?;
        }
        // Schema-level SQLite migrations are no-ops on Fjall's schema-free typed records.
        DatabaseMaintenanceTask::UpdateTableForGroupNames
        | DatabaseMaintenanceTask::AddFriendLogFriendNumber
        | DatabaseMaintenanceTask::UpdateTableForAvatarHistory
        | DatabaseMaintenanceTask::AddLegacyPerformanceIndexes
        | DatabaseMaintenanceTask::AddV17GlobalPerformanceIndexes
        | DatabaseMaintenanceTask::AddNotificationPerformanceIndexes
        | DatabaseMaintenanceTask::ImportUpstreamPrintFavorites => {
            db.store()?;
        }
        DatabaseMaintenanceTask::CleanLegendFromFriendLog => {
            db.with_store(|store| {
                let owners = scan_owners_by_tag(store, Partition::Friends, FRIEND_TAG_HISTORY)?;
                let mut batch = store.batch();
                let mut changed = false;
                for owner in owners {
                    let prefix = tagged_ts_prefix(FRIEND_TAG_HISTORY, &owner);
                    for (key, rec) in store
                        .scan_prefix_typed::<FriendLogEventRecord>(Partition::Friends, prefix)?
                    {
                        let is_legend_flip = rec.event_type == "TrustLevel"
                            && rec.created_at.as_str() > "2022-05-04T01:00:00.000Z"
                            && ((rec.trust_level == "Veteran User"
                                && rec.previous_trust_level == "Trusted User")
                                || (rec.trust_level == "Trusted User"
                                    && rec.previous_trust_level == "Veteran User"));
                        if is_legend_flip {
                            batch.delete(Partition::Friends, key)?;
                            changed = true;
                        }
                    }
                }
                if changed {
                    batch.commit()?;
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::FixGameLogTraveling => {
            db.with_store(|store| {
                let owners = scan_all_primary_owners(store)?;
                let owner_refs: Vec<&str> = owners.iter().map(String::as_str).collect();
                let join_leave = scan_kind(store, &owner_refs, GameLogKind::JoinLeave, None)?;

                let mut joins_by_name = HashMap::<String, Vec<(String, String)>>::new();
                for (_, rec) in &join_leave {
                    if rec.event_type == "OnPlayerJoined" && !rec.location.is_empty() {
                        joins_by_name
                            .entry(rec.display_name.clone())
                            .or_default()
                            .push((rec.created_at.clone(), rec.location.clone()));
                    }
                }
                for joins in joins_by_name.values_mut() {
                    joins.sort_by(|a, b| a.0.cmp(&b.0));
                }

                let repo = GameLogRepo::new(store);
                let mut batch = store.batch();
                let mut changed = false;
                for (owner, rec) in &join_leave {
                    if rec.event_type != "OnPlayerLeft" || rec.location != "traveling" {
                        continue;
                    }
                    let Some(joins) = joins_by_name.get(&rec.display_name) else {
                        continue;
                    };
                    let Some((_, location)) = joins
                        .iter()
                        .rev()
                        .find(|(joined_at, _)| joined_at <= &rec.created_at)
                    else {
                        continue;
                    };
                    let mut updated = rec.clone();
                    updated.location = location.clone();
                    updated.world_id = world_id_from_location(location).to_owned();
                    remove_record_in_batch(&mut batch, owner, rec)?;
                    repo.write_to_batch(&mut batch, owner, &updated)?;
                    changed = true;
                }
                if changed {
                    batch.commit()?;
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::FixNegativeGPS => {
            db.with_store(|store| {
                let owners = scan_owners_by_tag(store, Partition::Feed, tags::PRIMARY)?;
                let mut batch = store.batch();
                let mut changed = false;
                for owner in owners {
                    let prefix =
                        secondary_ts_prefix(tags::IDX_KIND, &owner, FeedKind::Gps.as_str());
                    for (idx_key, _) in store.scan_prefix_raw(Partition::Feed, prefix)? {
                        let Some((ts, seq)) =
                            vrcx_0_store_fjall::keys::decode_ts_key_tail(&idx_key)
                        else {
                            continue;
                        };
                        let pk = tagged_ts_key(tags::PRIMARY, &owner, ts, seq);
                        let Some(mut rec) = store.get_typed::<FeedRecord>(Partition::Feed, &pk)?
                        else {
                            continue;
                        };
                        if rec.time_ms < 0 {
                            rec.time_ms = 0;
                            batch.put_typed(Partition::Feed, pk, &rec)?;
                            changed = true;
                        }
                    }
                }
                if changed {
                    batch.commit()?;
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::FixBrokenLeaveEntries => {
            db.with_store(|store| {
                let owners = scan_all_primary_owners(store)?;
                let owner_refs: Vec<&str> = owners.iter().map(String::as_str).collect();
                let mut instance_times = HashMap::<String, i64>::new();
                for (_, rec) in scan_kind(store, &owner_refs, GameLogKind::Location, None)? {
                    *instance_times.entry(rec.location).or_default() += rec.time_ms;
                }

                let repo = GameLogRepo::new(store);
                let mut batch = store.batch();
                let mut changed = false;
                for (owner, rec) in scan_kind(store, &owner_refs, GameLogKind::JoinLeave, None)? {
                    if rec.event_type != "OnPlayerLeft" || rec.time_ms <= 0 {
                        continue;
                    }
                    if instance_times
                        .get(&rec.location)
                        .is_some_and(|instance_time| rec.time_ms > *instance_time)
                    {
                        let mut updated = rec.clone();
                        updated.time_ms = 0;
                        remove_record_in_batch(&mut batch, &owner, &rec)?;
                        repo.write_to_batch(&mut batch, &owner, &updated)?;
                        changed = true;
                    }
                }
                if changed {
                    batch.commit()?;
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::FixBrokenGroupInvites => {
            delete_notifications_matching(db, |rec| rec.notification_type.contains('.'))?;
        }
        DatabaseMaintenanceTask::FixBrokenNotifications => {
            delete_notifications_matching(db, |rec| rec.created_at.is_empty())?;
        }
        DatabaseMaintenanceTask::FixBrokenGroupChange => {
            delete_notifications_matching(db, |rec| {
                rec.notification_type == "groupChange"
                    && rec.created_at.as_str() < "2024-04-23T03:00:00.000Z"
            })?;
        }
        DatabaseMaintenanceTask::FixCancelFriendRequestTypo => {
            db.with_store(|store| {
                let owners = scan_owners_by_tag(store, Partition::Friends, FRIEND_TAG_HISTORY)?;
                let mut batch = store.batch();
                let mut changed = false;
                for owner in owners {
                    let prefix = tagged_ts_prefix(FRIEND_TAG_HISTORY, &owner);
                    for (key, mut rec) in store
                        .scan_prefix_typed::<FriendLogEventRecord>(Partition::Friends, prefix)?
                    {
                        if rec.event_type == "CancelFriendRequst" {
                            rec.event_type = "CancelFriendRequest".to_owned();
                            batch.put_typed(Partition::Friends, key, &rec)?;
                            changed = true;
                        }
                    }
                }
                if changed {
                    batch.commit()?;
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::FixBrokenGameLogDisplayNames => {
            db.with_store(|store| {
                let owners = scan_all_primary_owners(store)?;
                let owner_refs: Vec<&str> = owners.iter().map(String::as_str).collect();
                let mut rows = scan_kind(store, &owner_refs, GameLogKind::JoinLeave, None)?;
                rows.sort_by_key(|a| a.1.seq);

                let mut existing = HashSet::<(String, String, String)>::new();
                for (_, rec) in &rows {
                    existing.insert((
                        rec.created_at.clone(),
                        rec.event_type.clone(),
                        rec.display_name.clone(),
                    ));
                }

                for (owner, rec) in rows {
                    if !rec.display_name.contains(" (") {
                        continue;
                    }
                    let new_display_name = rec
                        .display_name
                        .split(" (")
                        .next()
                        .unwrap_or_default()
                        .to_string();
                    let new_key = (
                        rec.created_at.clone(),
                        rec.event_type.clone(),
                        new_display_name.clone(),
                    );
                    if existing.contains(&new_key) {
                        continue;
                    }
                    let mut updated = rec.clone();
                    updated.display_name = new_display_name;
                    rewrite_gamelog_record(store, &owner, &rec, &updated)?;
                    existing.insert(new_key);
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::RepairZeroCopresenceDurations => {
            repair_zero_copresence_durations(db)?;
        }
        DatabaseMaintenanceTask::RepairEmptyLeaveLocations => {
            repair_empty_leave_locations(db)?;
        }
        DatabaseMaintenanceTask::RepairExpiredNotificationsSeen => {
            db.with_store(|store| {
                let owners = scan_owners_by_tag(store, Partition::Notifications, tags::IDX_FILE)?;
                for owner in owners {
                    let prefix =
                        vrcx_0_store_fjall::keys::tagged_entity_prefix(tags::IDX_FILE, &owner);
                    let mut batch = store.batch();
                    let mut changed = false;
                    for (id_key, mut rec) in store
                        .scan_prefix_typed::<NotificationRecord>(Partition::Notifications, prefix)?
                    {
                        if rec.expired && !rec.seen {
                            rec.seen = true;
                            batch.put_typed(Partition::Notifications, id_key, &rec)?;
                            batch.delete(
                                Partition::Notifications,
                                tagged_ts_key(tags::IDX_SEEN, &owner, rec.created_at_ms, rec.seq),
                            )?;
                            changed = true;
                        }
                    }
                    if changed {
                        batch.commit()?;
                    }
                }
                Ok(())
            })?;
        }
        DatabaseMaintenanceTask::ImportUpstreamHmdNotificationSettings => {
            import_upstream_hmd_notification_settings(db)?;
        }
    }
    Ok(())
}

fn delete_notifications_matching(
    db: &DatabaseService,
    predicate: impl Fn(&NotificationRecord) -> bool,
) -> Result<(), Error> {
    db.with_store(|store| {
        let owners = scan_owners_by_tag(store, Partition::Notifications, tags::IDX_FILE)?;
        for owner in owners {
            let prefix = vrcx_0_store_fjall::keys::tagged_entity_prefix(tags::IDX_FILE, &owner);
            let mut batch = store.batch();
            let mut changed = false;
            for (id_key, rec) in
                store.scan_prefix_typed::<NotificationRecord>(Partition::Notifications, prefix)?
            {
                if predicate(&rec) {
                    NotificationsRepo::remove_indexes(&mut batch, &owner, &rec)?;
                    batch.delete(Partition::Notifications, id_key)?;
                    changed = true;
                }
            }
            if changed {
                batch.commit()?;
            }
        }
        Ok(())
    })
}

const HMD_NOTIFICATION_POSITION_CONFIG_KEY: &str = "hmdNotificationPosition";
const HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY: &str = "hmdNotificationTimeout";
const UPSTREAM_NOTIFICATION_POSITION_CONFIG_KEY: &str = "VRCX_notificationPosition";
const UPSTREAM_NOTIFICATION_TIMEOUT_CONFIG_KEY: &str = "VRCX_notificationTimeout";

fn import_upstream_hmd_notification_settings(db: &DatabaseService) -> Result<(), Error> {
    if crate::config::get_raw(db, HMD_NOTIFICATION_POSITION_CONFIG_KEY)?.is_none() {
        let position = crate::config::get_raw(db, UPSTREAM_NOTIFICATION_POSITION_CONFIG_KEY)?;
        if let Some(position) = position.as_deref().and_then(|position| {
            ["top", "center", "bottom"]
                .into_iter()
                .find(|prefix| position.trim().starts_with(prefix))
        }) {
            crate::config::set_string(db, HMD_NOTIFICATION_POSITION_CONFIG_KEY, position)?;
        }
    }
    if crate::config::get_raw(db, HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY)?.is_none() {
        let timeout = crate::config::get_raw(db, UPSTREAM_NOTIFICATION_TIMEOUT_CONFIG_KEY)?
            .and_then(|timeout| timeout.trim().parse::<u64>().ok())
            .filter(|timeout| *timeout >= 1_000);
        if let Some(timeout) = timeout {
            crate::config::set_string(
                db,
                HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY,
                &timeout.min(30_000).to_string(),
            )?;
        }
    }
    Ok(())
}

pub const PRINT_FAVORITE_IDS_CONFIG_KEY: &str = "autoDeletePrintsFavoriteIds";

pub fn database_maintenance_table_sizes_get(
    db: &DatabaseService,
    user_id: String,
) -> Result<MaintenanceTableSizesOutput, Error> {
    ensure_game_log_tables(db)?;

    let user_id = normalize_text(user_id);
    db.with_store(|store| {
        let owners = scan_all_primary_owners(store)?;
        let count_gamelog = |kind: GameLogKind| -> Result<i64, Error> {
            let mut total = 0usize;
            for owner in &owners {
                total += store.count_prefix(
                    Partition::GameLog,
                    secondary_ts_prefix(tags::IDX_KIND, owner, kind.as_str()),
                )?;
            }
            Ok(total as i64)
        };

        let mut output = MaintenanceTableSizesOutput {
            gps: 0,
            status: 0,
            bio: 0,
            avatar: 0,
            online_offline: 0,
            friend_log_history: 0,
            notification: 0,
            location: count_gamelog(GameLogKind::Location)?,
            join_leave: count_gamelog(GameLogKind::JoinLeave)?,
            portal_spawn: count_gamelog(GameLogKind::PortalSpawn)?,
            video_play: count_gamelog(GameLogKind::VideoPlay)?,
            event: count_gamelog(GameLogKind::Event)?,
            external: count_gamelog(GameLogKind::External)?,
            resource_load: count_gamelog(GameLogKind::ResourceLoad)?,
        };

        if !user_id.is_empty() {
            normalize_user_table_prefix(&user_id)?;
            let count_feed = |kind: FeedKind| -> Result<i64, Error> {
                Ok(store.count_prefix(
                    Partition::Feed,
                    secondary_ts_prefix(tags::IDX_KIND, &user_id, kind.as_str()),
                )? as i64)
            };
            output.gps = count_feed(FeedKind::Gps)?;
            output.status = count_feed(FeedKind::Status)?;
            output.bio = count_feed(FeedKind::Bio)?;
            output.avatar = count_feed(FeedKind::Avatar)?;
            output.online_offline = count_feed(FeedKind::OnlineOffline)?;
            output.friend_log_history = store.count_prefix(
                Partition::Friends,
                tagged_ts_prefix(FRIEND_TAG_HISTORY, &user_id),
            )? as i64;
            output.notification = store.count_prefix(
                Partition::Notifications,
                tagged_ts_prefix(tags::PRIMARY, &user_id),
            )? as i64;
        }
        Ok(output)
    })
}

#[cfg(test)]
mod tests;
