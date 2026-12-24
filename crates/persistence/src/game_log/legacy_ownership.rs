use std::collections::HashSet;

use vrcx_0_store_fjall::keys::{GLOBAL_SCOPE, tags};
use vrcx_0_store_fjall::repos::{FeedKind, GameLogRepo};
use vrcx_0_store_fjall::Partition;

use crate::common::normalize_text;
use crate::config;
use crate::ownership::OwnerId;
use crate::database::DatabaseService;
use crate::Error;

use super::store_helpers::{remove_record_in_batch, scan_all_primary};

const OWNERSHIP_DECIDED_KEY: &str = "VRCX_0_legacyOwnershipDecided";

pub(crate) fn claim_legacy_ownership(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<(), Error> {
    let owner = normalize_text(owner_user_id.as_str());
    if owner.is_empty() || config::get_string(db, OWNERSHIP_DECIDED_KEY, "0")? == "1" {
        return Ok(());
    }

    let should_claim = count_feed_gps_owners(db)? == 1;
    if should_claim {
        db.with_store(|store| {
            let unassigned = scan_all_primary(store, &[""])?;
            if !unassigned.is_empty() {
                let repo = GameLogRepo::new(store);
                let mut wb = store.batch();
                for (_, rec) in unassigned {
                    remove_record_in_batch(&mut wb, "", &rec)?;
                    repo.write_to_batch(&mut wb, &owner, &rec)?;
                }
                wb.commit()?;
            }
            Ok(())
        })?;
        crate::favorites::claim_unassigned_friend_groups(db, owner_user_id)?;
    }

    config::set_string(db, OWNERSHIP_DECIDED_KEY, "1")?;
    Ok(())
}

fn count_feed_gps_owners(db: &DatabaseService) -> Result<usize, Error> {
    db.with_store(|store| {
        let mut owners = HashSet::new();
        let prefix = [tags::PRIMARY, 0u8];
        for (k, v) in store.scan_prefix_raw(Partition::Feed, prefix)? {
            let Some(rest) = k.strip_prefix(&prefix) else {
                continue;
            };
            let Some(pos) = rest.iter().position(|&b| b == 0u8) else {
                continue;
            };
            let Ok(owner) = std::str::from_utf8(&rest[..pos]) else {
                continue;
            };
            if owner == GLOBAL_SCOPE || owner.is_empty() {
                continue;
            }
            if let Ok(rec) =
                vrcx_0_store_fjall::codec::decode_bin::<vrcx_0_store_fjall::repos::FeedRecord>(&v)
            {
                if rec.effective_kind() == FeedKind::Gps {
                    owners.insert(owner.to_owned());
                }
            }
        }
        Ok(owners.len())
    })
}
