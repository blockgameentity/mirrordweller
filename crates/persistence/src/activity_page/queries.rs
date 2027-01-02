use std::collections::BTreeSet;

use vrcx_0_store_fjall::keys::{decode_ts_key_tail, secondary_ts_prefix, tagged_ts_key, tags};
use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord};
use vrcx_0_store_fjall::Partition;

use crate::activity::activity_iso_from_ms;
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

fn owners_for(owner_user_id: &OwnerId) -> Vec<&str> {
    let owner = owner_user_id.as_str().trim();
    if owner.is_empty() {
        vec![""]
    } else {
        vec![owner, ""]
    }
}

pub fn first_source_created_at(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<String, Error> {
    let owners = owners_for(owner_user_id);
    db.with_store(|store| {
        let mut min_at: Option<String> = None;
        for scope in &owners {
            let pfx = secondary_ts_prefix(tags::IDX_KIND, scope, GameLogKind::Location.as_str());
            for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
                let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                    continue;
                };
                let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
                if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                    if !rec.created_at.is_empty()
                        && min_at.as_ref().is_none_or(|m| rec.created_at < *m)
                    {
                        min_at = Some(rec.created_at);
                    }
                }
            }
        }
        Ok(min_at.unwrap_or_default())
    })
}

pub fn world_ids_before(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    before_ms: i64,
) -> Result<BTreeSet<String>, Error> {
    let owners = owners_for(owner_user_id);
    let before_iso = activity_iso_from_ms(before_ms);
    db.with_store(|store| {
        let mut worlds = BTreeSet::new();
        for scope in &owners {
            let pfx = secondary_ts_prefix(tags::IDX_KIND, scope, GameLogKind::Location.as_str());
            for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
                let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                    continue;
                };
                let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
                if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                    if rec.created_at < before_iso && rec.world_id.starts_with("wrld_") {
                        worlds.insert(rec.world_id);
                    }
                }
            }
        }
        Ok(worlds)
    })
}

pub fn encountered_user_ids(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<BTreeSet<String>, Error> {
    let owner = owner_user_id.as_str();
    let owners = owners_for(owner_user_id);
    let from_iso = from_ms.map(activity_iso_from_ms);
    let to_iso = to_ms.map(activity_iso_from_ms);
    db.with_store(|store| {
        let mut users = BTreeSet::new();
        for scope in &owners {
            let pfx = secondary_ts_prefix(tags::IDX_KIND, scope, GameLogKind::JoinLeave.as_str());
            for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
                let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                    continue;
                };
                let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
                if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                    if rec.user_id.trim().is_empty() || rec.user_id == owner {
                        continue;
                    }
                    if from_iso
                        .as_deref()
                        .is_some_and(|f| rec.created_at.as_str() < f)
                    {
                        continue;
                    }
                    if to_iso
                        .as_deref()
                        .is_some_and(|t| rec.created_at.as_str() >= t)
                    {
                        continue;
                    }
                    users.insert(rec.user_id);
                }
            }
        }
        Ok(users)
    })
}
