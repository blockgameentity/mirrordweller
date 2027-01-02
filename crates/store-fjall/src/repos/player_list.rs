//! Player list query helpers backed by [`GameLogRepo`], [`WorldsRepo`], and
//! [`Partition::PlayerList`].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::keys::world_id_from_location;
use crate::repos::cache_entities::{CacheEntityRecord, WorldsRepo};
use crate::repos::game_log::{GameLogKind, GameLogQuery, GameLogRepo};
use crate::store::{FjallStore, Result};

/// Instance activity row matching VRCX-0's `InstanceActivityRowOutput`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceActivityRow {
    pub seq: u64,
    pub created_at: String,
    pub created_at_ms: u64,
    pub event_type: String,
    pub display_name: String,
    pub location: String,
    pub user_id: String,
    pub time_ms: i64,
}

/// Repository facade providing VRCX-0's `player_list` queries over Fjall.
pub struct PlayerListRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> PlayerListRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    /// Returns all `created_at` timestamps for `user_id` newest-first.
    pub fn instance_activity_dates(&self, owner: &str, user_id: &str) -> Result<Vec<String>> {
        let uid = user_id.trim();
        if uid.is_empty() {
            return Ok(Vec::new());
        }
        let rows = GameLogRepo::new(self.store).query(
            owner,
            &GameLogQuery {
                kinds: vec![GameLogKind::JoinLeave],
                user_id: Some(uid.to_owned()),
                limit: usize::MAX,
                ..GameLogQuery::default()
            },
        )?;
        Ok(rows
            .into_iter()
            .filter(|r| !r.created_at.is_empty())
            .map(|r| r.created_at)
            .collect())
    }

    /// Returns `OnPlayerLeft` rows overlapping `[start_ms, end_ms]`, sorted
    /// chronologically ascending, excluding `"traveling"` locations.
    pub fn instance_activity_rows(
        &self,
        owner: &str,
        start_ms: u64,
        end_ms: u64,
    ) -> Result<Vec<InstanceActivityRow>> {
        let leaves =
            GameLogRepo::new(self.store).scan_leave_rollups(owner, Some(start_ms), None)?;
        let mut out: Vec<InstanceActivityRow> = leaves
            .into_iter()
            .filter(|leave| {
                let loc = leave.location.trim();
                if loc.is_empty() || loc == "traveling" {
                    return false;
                }
                let joined_at = leave
                    .created_at_ms
                    .saturating_sub(leave.time_ms.max(0) as u64);
                joined_at <= end_ms && leave.created_at_ms >= start_ms
            })
            .map(|leave| InstanceActivityRow {
                seq: leave.seq,
                created_at: leave.created_at,
                created_at_ms: leave.created_at_ms,
                event_type: "OnPlayerLeft".into(),
                display_name: leave.display_name,
                location: leave.location,
                user_id: leave.user_id,
                time_ms: leave.time_ms,
            })
            .collect();
        out.sort_by(|a, b| {
            a.created_at_ms
                .cmp(&b.created_at_ms)
                .then_with(|| a.seq.cmp(&b.seq))
        });
        Ok(out)
    }

    /// Resolves world summaries from [`WorldsRepo`], falling back to the latest
    /// world name seen in [`GameLogRepo`] for missing cache rows.
    pub fn world_summaries(
        &self,
        owner: &str,
        world_ids: &[String],
    ) -> Result<BTreeMap<String, CacheEntityRecord>> {
        let unique: BTreeSet<String> = world_ids
            .iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        let worlds_repo = WorldsRepo::new(self.store);
        let gamelog_repo = GameLogRepo::new(self.store);
        let mut out = BTreeMap::new();
        for wid in unique {
            if let Some(cached) = worlds_repo.get(&wid)? {
                out.insert(wid, cached);
                continue;
            }
            let name = gamelog_repo
                .query(
                    owner,
                    &GameLogQuery {
                        kinds: vec![GameLogKind::Location],
                        world_id: Some(wid.clone()),
                        limit: 1,
                        ..GameLogQuery::default()
                    },
                )?
                .into_iter()
                .find(|r| world_id_from_location(&r.location) == wid && !r.world_name.is_empty())
                .map(|r| r.world_name)
                .unwrap_or_default();
            out.insert(
                wid.clone(),
                CacheEntityRecord {
                    id: wid,
                    name,
                    ..CacheEntityRecord::default()
                },
            );
        }
        Ok(out)
    }
}
