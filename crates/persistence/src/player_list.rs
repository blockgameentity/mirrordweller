use std::collections::{BTreeSet, HashMap};

use vrcx_0_contracts::player_list::InstanceActivityRowOutput;
use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::repos::{GameLogKind, GameLogQuery, GameLogRepo, WorldsRepo};

use crate::common::normalize_text;
use crate::database::DatabaseService;
use crate::game_log::store_helpers::query_owners;
use crate::ownership::OwnerId;
use crate::worlds::{world_summary_from_record, WorldSummaryOutput};
use crate::Error;

pub fn instance_activity_dates_get(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    user_id: String,
) -> Result<Vec<String>, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(Vec::new());
    }
    let owner = normalize_text(owner_user_id.as_str());
    db.with_store(|store| {
        let query = GameLogQuery {
            kinds: vec![GameLogKind::JoinLeave],
            user_id: Some(user_id),
            limit: usize::MAX,
            ..GameLogQuery::default()
        };
        let repo = GameLogRepo::new(store);
        let mut dates = Vec::new();
        for scope in query_owners(&owner) {
            for rec in repo.query(scope, &query)? {
                if !rec.created_at.is_empty() {
                    dates.push(rec.created_at);
                }
            }
        }
        dates.sort_by(|a, b| b.cmp(a));
        Ok(dates)
    })
}

pub fn instance_activity_rows_get(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    start_date: String,
    end_date: String,
) -> Result<Vec<InstanceActivityRowOutput>, Error> {
    let owner = normalize_text(owner_user_id.as_str());
    let start_ms = parse_iso_to_ms(&start_date) as i64;
    let end_ms = parse_iso_to_ms(&end_date) as i64;
    db.with_store(|store| {
        let query = GameLogQuery {
            kinds: vec![GameLogKind::JoinLeave],
            from_ts_ms: Some(start_ms.max(0) as u64),
            limit: usize::MAX,
            ..GameLogQuery::default()
        };
        let repo = GameLogRepo::new(store);
        let mut rows = Vec::new();
        for scope in query_owners(&owner) {
            for rec in repo.query(scope, &query)? {
                if rec.event_type != "OnPlayerLeft" || is_traveling_location(&rec.location) {
                    continue;
                }
                let leave_ms = rec.created_at_ms as i64;
                let join_ms = leave_ms.saturating_sub(rec.time_ms.max(0));
                if join_ms <= end_ms && leave_ms >= start_ms {
                    rows.push(rec);
                }
            }
        }
        rows.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.seq.cmp(&b.seq))
        });
        Ok(rows
            .into_iter()
            .map(|rec| InstanceActivityRowOutput {
                id: rec.seq as i64,
                created_at: rec.created_at,
                r#type: rec.event_type,
                display_name: rec.display_name,
                location: rec.location,
                user_id: rec.user_id,
                time: rec.time_ms,
            })
            .collect())
    })
}

fn empty_world_summary(id: String, name: String) -> WorldSummaryOutput {
    WorldSummaryOutput {
        id,
        author_id: String::new(),
        author_name: String::new(),
        created_at: Default::default(),
        description: String::new(),
        image_url: String::new(),
        name,
        release_status: Default::default(),
        thumbnail_image_url: String::new(),
        updated_at: Default::default(),
        version: 0,
    }
}

pub fn world_summaries_get(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    world_ids: Vec<String>,
) -> Result<HashMap<String, WorldSummaryOutput>, Error> {
    let world_ids: BTreeSet<String> = world_ids
        .into_iter()
        .map(normalize_text)
        .filter(|value| !value.is_empty())
        .collect();
    if world_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let owner = normalize_text(owner_user_id.as_str());
    db.with_store(|store| {
        let worlds_repo = WorldsRepo::new(store);
        let mut summaries = HashMap::new();
        for id in &world_ids {
            if let Some(world) = worlds_repo.get(id)? {
                summaries.insert(id.clone(), world_summary_from_record(world));
            }
        }
        let missing: BTreeSet<&String> = world_ids
            .iter()
            .filter(|id| !summaries.get(*id).is_some_and(|w| !w.name.is_empty()))
            .collect();
        if !missing.is_empty() {
            let query = GameLogQuery {
                kinds: vec![GameLogKind::Location],
                limit: usize::MAX,
                ..GameLogQuery::default()
            };
            let repo = GameLogRepo::new(store);
            let mut latest_by_world: HashMap<String, (u64, String)> = HashMap::new();
            for scope in query_owners(&owner) {
                for rec in repo.query(scope, &query)? {
                    if rec.world_name.is_empty() || !missing.contains(&rec.world_id) {
                        continue;
                    }
                    latest_by_world
                        .entry(rec.world_id)
                        .and_modify(|entry| {
                            if rec.seq > entry.0 {
                                *entry = (rec.seq, rec.world_name.clone());
                            }
                        })
                        .or_insert_with(|| (rec.seq, rec.world_name));
                }
            }
            for (world_id, (_, world_name)) in latest_by_world {
                summaries.insert(world_id.clone(), empty_world_summary(world_id, world_name));
            }
        }
        Ok(summaries)
    })
}

pub(crate) fn is_traveling_location(location: &str) -> bool {
    matches!(location.trim(), "traveling" | "traveling:traveling")
}

#[cfg(test)]
mod tests;
