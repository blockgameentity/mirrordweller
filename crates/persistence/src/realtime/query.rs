use std::collections::HashSet;

use vrcx_0_store_fjall::keys::{decode_ts_key_tail, secondary_ts_prefix, tagged_ts_key, tags};
use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord};
use vrcx_0_store_fjall::Partition;

use crate::database::DatabaseService;
use crate::Error;

pub fn lookup_game_log_world_name(db: &DatabaseService, world_id: &str) -> Result<String, Error> {
    let world_id = world_id.trim();
    if world_id.is_empty() {
        return Ok(String::new());
    }
    db.with_store(|store| {
        let mut owners = HashSet::new();
        let prefix = [tags::PRIMARY, 0u8];
        for (k, _) in store.scan_prefix_raw(Partition::GameLog, prefix)? {
            if let Some(rest) = k.strip_prefix(&prefix) {
                if let Some(pos) = rest.iter().position(|&b| b == 0u8) {
                    if let Ok(owner) = std::str::from_utf8(&rest[..pos]) {
                        owners.insert(owner.to_owned());
                    }
                }
            }
        }
        let mut best: Option<(u64, String)> = None;
        for owner in owners {
            let pfx = secondary_ts_prefix(tags::IDX_WORLD, &owner, world_id);
            for (k, _) in store.scan_prefix_raw(Partition::GameLog, pfx)? {
                let Some((ts, seq)) = decode_ts_key_tail(&k) else {
                    continue;
                };
                let pk = tagged_ts_key(tags::PRIMARY, &owner, ts, seq);
                if let Some(rec) = store.get_typed::<GameLogRecord>(Partition::GameLog, pk)? {
                    if rec.effective_kind() == GameLogKind::Location {
                        let rank = if rec.seq & (1u64 << 63) != 0 {
                            (0x4000_u64 << 48) | (rec.seq & 0x0000_FFFF_FFFF_FFFF)
                        } else {
                            rec.seq & (i64::MAX as u64)
                        };
                        if best.as_ref().is_none_or(|(b, _)| rank > *b) {
                            best = Some((rank, rec.world_name.trim().to_owned()));
                        }
                    }
                }
            }
        }
        Ok(best.map(|(_, name)| name).unwrap_or_default())
    })
}
