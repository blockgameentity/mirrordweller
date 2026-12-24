use std::collections::{BTreeSet, HashMap, HashSet};

use vrcx_0_store_fjall::keys::{decode_ts_key_tail, secondary_ts_prefix, tagged_ts_key, tags};
use vrcx_0_store_fjall::repos::{FriendsRepo, GameLogKind, GameLogRecord};
use vrcx_0_store_fjall::Partition;

use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

/// Resolve the latest known world name for each world id from the global game log.
pub(crate) fn world_names_for_ids(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    world_ids: &BTreeSet<String>,
) -> Result<HashMap<String, String>, Error> {
    if world_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let owner = owner_user_id.as_str().trim();
    let owners: Vec<&str> = if owner.is_empty() {
        vec![""]
    } else {
        vec![owner, ""]
    };
    db.with_store(|store| {
        let mut names = HashMap::new();
        for wid in world_ids {
            let mut best: Option<(u64, String)> = None;
            for scope in &owners {
                let pfx = secondary_ts_prefix(tags::IDX_WORLD, scope, wid);
                for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
                    let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                        continue;
                    };
                    let pk = tagged_ts_key(tags::PRIMARY, scope, ts, seq);
                    if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                        if rec.effective_kind() == GameLogKind::Location
                            && !rec.world_name.trim().is_empty()
                        {
                            let rank = if rec.seq & (1u64 << 63) != 0 {
                                (0x4000_u64 << 48) | (rec.seq & 0x0000_FFFF_FFFF_FFFF)
                            } else {
                                rec.seq & (i64::MAX as u64)
                            };
                            if best.as_ref().is_none_or(|(b, _)| rank > *b) {
                                best = Some((rank, rec.world_name));
                            }
                        }
                    }
                }
            }
            if let Some((_, name)) = best {
                names.insert(wid.clone(), name);
            }
        }
        Ok(names)
    })
}

pub(crate) fn current_friend_id_set(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<HashSet<String>, Error> {
    let owner = owner_user_id.as_str().trim();
    if owner.is_empty() {
        return Ok(HashSet::new());
    }
    db.with_store(|store| {
        Ok(FriendsRepo::new(store)
            .current_id_set(owner)?
            .into_iter()
            .collect())
    })
}

pub(crate) fn classify_access_bucket(location: &str) -> &'static str {
    if location.contains("~private(") && location.contains("~canRequestInvite") {
        "invitePlus"
    } else if location.contains("~private(") {
        "invite"
    } else if location.contains("~friends(") {
        "friends"
    } else if location.contains("~hidden(") {
        "friendsPlus"
    } else if location.contains("~group(") {
        "group"
    } else if location.starts_with("wrld_") && location.contains(':') {
        "public"
    } else {
        "unknown"
    }
}

pub(crate) fn world_id_from_location(location: &str) -> &str {
    if location.starts_with("wrld_") {
        location.split(':').next().unwrap_or(location)
    } else {
        ""
    }
}

pub fn normalize_access_bucket(access_type: &str) -> String {
    match access_type {
        "" => "unknown".into(),
        "invite+" => "invitePlus".into(),
        "friends+" => "friendsPlus".into(),
        other => other.to_string(),
    }
}

pub(crate) fn millis_to_minutes(millis: i64) -> i64 {
    millis / 60_000
}

pub(crate) fn format_minutes(minutes: i64) -> String {
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let hours = minutes / 60;
    let remainder = minutes % 60;
    if remainder == 0 {
        format!("{hours}h")
    } else {
        format!("{hours}h {remainder}m")
    }
}

pub(crate) fn clamped_optional_limit(limit: Option<i64>, default: i64, max: i64) -> i64 {
    limit.unwrap_or(default).clamp(1, max)
}

pub(crate) fn date_part(value: &str) -> String {
    value.chars().take(10).collect()
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LatestName {
    name: String,
    at: String,
}

impl LatestName {
    pub(crate) fn observe(&mut self, name: &str, created_at: &str) {
        if self.name.is_empty() || created_at > self.at.as_str() {
            self.name = name.to_string();
            self.at = created_at.to_string();
        }
    }

    pub(crate) fn into_name(self) -> String {
        self.name
    }
}
