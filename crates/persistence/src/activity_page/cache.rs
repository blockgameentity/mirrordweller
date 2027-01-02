use vrcx_0_contracts::activity_page::{ActivityPageView, CachedActivityPage as CachedPage};
use vrcx_0_store_fjall::keys::{
    decode_ts_key_tail, secondary_ts_prefix, tagged_ts_key, tagged_ts_prefix, tags,
};
use vrcx_0_store_fjall::repos::{
    ActivityPageCacheRecord, ActivityRepo, FriendLogEventRecord, GameLogKind, GameLogRecord,
};
use vrcx_0_store_fjall::{FjallStore, Partition};

use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

pub fn read_cached_page(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    range_days: i64,
) -> Result<Option<CachedPage>, Error> {
    let owner = owner_user_id.as_str().trim();
    db.with_store(|store| {
        let Some(rec) = ActivityRepo::new(store).get_page_cache(owner, owner, range_days)? else {
            return Ok(None);
        };
        let Ok(view) = serde_json::from_str::<ActivityPageView>(&rec.payload_json) else {
            return Ok(None);
        };
        Ok(Some(CachedPage {
            view,
            built_from_cursor: rec.built_from_cursor,
            payload_version: rec.payload_version,
        }))
    })
}

pub fn write_cached_page(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    range_days: i64,
    payload_version: i64,
    view: &ActivityPageView,
) -> Result<(), Error> {
    let owner = owner_user_id.as_str().trim();
    let payload_json = serde_json::to_string(view)
        .map_err(|error| Error::Custom(format!("failed to encode activity page cache: {error}")))?;
    let rec = ActivityPageCacheRecord {
        user_id: owner.to_owned(),
        range_days,
        payload_version,
        built_from_cursor: view.built_from_cursor.clone(),
        payload_json,
        built_at: view.built_at.clone(),
    };
    db.with_store(|store| {
        ActivityRepo::new(store).put_page_cache(owner, &rec)?;
        Ok(())
    })
}

pub fn source_cursor(db: &DatabaseService, owner_user_id: &OwnerId) -> Result<String, Error> {
    let owner = owner_user_id.as_str().trim();
    let owners: Vec<&str> = if owner.is_empty() {
        vec![""]
    } else {
        vec![owner, ""]
    };
    db.with_store(|store| {
        let location = gamelog_signature(store, &owners, GameLogKind::Location, true)?;
        let join_leave = gamelog_signature(store, &owners, GameLogKind::JoinLeave, true)?;
        let video_play = gamelog_signature(store, &owners, GameLogKind::VideoPlay, false)?;
        let portal_spawn = gamelog_signature(store, &owners, GameLogKind::PortalSpawn, false)?;
        let resource_load = gamelog_signature(store, &owners, GameLogKind::ResourceLoad, false)?;

        let mut fl_max = String::new();
        let mut fl_count = 0_i64;
        for (_, rec) in store.scan_prefix_typed::<FriendLogEventRecord>(
            Partition::Friends,
            tagged_ts_prefix(b'h', owner),
        )? {
            if rec.created_at > fl_max {
                fl_max = rec.created_at;
            }
            fl_count += 1;
        }
        let friend_log = format!("{fl_max}:{fl_count}:0");
        Ok(format!(
            "{location}|{join_leave}|{video_play}|{portal_spawn}|{resource_load}|{friend_log}"
        ))
    })
}

fn gamelog_signature(
    store: &FjallStore,
    owners: &[&str],
    kind: GameLogKind,
    sum_time: bool,
) -> Result<String, Error> {
    let mut max_created = String::new();
    let mut count = 0_i64;
    let mut total_time = 0_i64;
    for scope in owners {
        let pfx = secondary_ts_prefix(tags::IDX_KIND, scope, kind.as_str());
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
            let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
            if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                if rec.created_at > max_created {
                    max_created = rec.created_at;
                }
                count += 1;
                if sum_time {
                    total_time += rec.time_ms;
                }
            }
        }
    }
    Ok(format!("{max_created}:{count}:{total_time}"))
}
