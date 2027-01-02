use chrono::{DateTime, Duration, Utc};
use vrcx_0_store_fjall::keys::{
    decode_ts_key_tail, secondary_ts_key, secondary_ts_prefix, tagged_ts_key, tags,
};
use vrcx_0_store_fjall::{ConfigRepo, FeedKind, FeedRecord, Partition};

use crate::common::normalize_text;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

use super::super::DatabaseService;

pub fn avatar_auto_cleanup_run(
    db: &DatabaseService,
    user_id: &str,
    now: DateTime<Utc>,
) -> Result<(), Error> {
    let owner = normalize_text(user_id);
    normalize_user_table_prefix(&owner)?;
    let cleanup_key = crate::config::resolve_config_key("VRCX_avatarAutoCleanup");
    let completed_key =
        crate::config::resolve_config_key(&format!("lastAvatarCleanupDate_{owner}"));

    db.with_store(|store| {
        let config_repo = ConfigRepo::new(store);
        let retention_days = config_repo
            .get_raw(&cleanup_key)?
            .as_deref()
            .map(str::trim)
            .and_then(parse_retention_days);
        let Some(retention_days) = retention_days else {
            return Ok(());
        };

        let last_completed = config_repo
            .get_raw(&completed_key)?
            .and_then(|value| DateTime::parse_from_rfc3339(&value).ok())
            .map(|value| value.with_timezone(&Utc));
        if last_completed
            .is_some_and(|last| last <= now && now.signed_duration_since(last) < Duration::days(7))
        {
            return Ok(());
        }

        let retention = Duration::try_days(retention_days)
            .ok_or_else(|| Error::Custom("Avatar cleanup retention is out of range.".into()))?;
        let cutoff = now
            .checked_sub_signed(retention)
            .ok_or_else(|| Error::Custom("Avatar cleanup cutoff is out of range.".into()))?;
        let completed_at = now.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();

        let prefix = secondary_ts_prefix(tags::IDX_KIND, &owner, FeedKind::Avatar.as_str());
        let mut batch = store.batch();
        for (idx_key, _) in store.scan_prefix_raw(Partition::Feed, prefix)? {
            let Some((ts, seq)) = decode_ts_key_tail(&idx_key) else {
                continue;
            };
            let pk = tagged_ts_key(tags::PRIMARY, &owner, ts, seq);
            let Some(rec) = store.get_typed::<FeedRecord>(Partition::Feed, &pk)? else {
                continue;
            };
            if parse_avatar_timestamp(&rec.created_at).is_some_and(|instant| instant < cutoff) {
                batch.delete(Partition::Feed, pk)?;
                batch.delete(Partition::Feed, idx_key)?;
                if !rec.user_id.trim().is_empty() {
                    batch.delete(
                        Partition::Feed,
                        secondary_ts_key(tags::IDX_USER, &owner, &rec.user_id, ts, seq),
                    )?;
                }
            }
        }
        batch.commit()?;
        config_repo.set_raw(&completed_key, &completed_at)?;
        Ok(())
    })
}

fn parse_avatar_timestamp(value: &str) -> Option<DateTime<Utc>> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&Utc));
    }
    for fmt in [
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
    ] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc));
        }
    }
    None
}

fn parse_retention_days(value: &str) -> Option<i64> {
    match value {
        "30" => Some(30),
        "90" => Some(90),
        "180" => Some(180),
        "365" => Some(365),
        _ => None,
    }
}
