use std::collections::{BTreeMap, BTreeSet, HashSet};

use vrcx_0_store_fjall::keys::{local_day_from_ms, parse_iso_to_ms, tagged_ts_prefix};
use vrcx_0_store_fjall::repos::{
    FriendLogEventRecord, FriendsRepo, GameLogRepo, LocalModerationRepo,
};
use vrcx_0_store_fjall::Partition;

use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

use super::caveats::copresence_caveats;
use super::helpers::{
    clamped_optional_limit, classify_access_bucket, current_friend_id_set, format_minutes,
    millis_to_minutes, normalize_access_bucket, world_id_from_location, world_names_for_ids,
};
use super::types::{
    CopresenceAudience, CopresenceGroupBy, CopresenceOrderBy, CopresenceSummaryInput,
    CopresenceSummaryOutput, CopresenceSummaryRow,
};

pub fn get_copresence_summary(
    db: &DatabaseService,
    input: CopresenceSummaryInput,
) -> Result<CopresenceSummaryOutput, Error> {
    let owner_user_id = OwnerId::new(
        input
            .owner_user_id
            .as_ref()
            .map(|id| id.as_str().trim())
            .unwrap_or_default(),
    );
    let owner = owner_user_id.as_str();
    let offset_minutes = input.utc_offset_minutes.unwrap_or(0) as i32;
    let limit = clamped_optional_limit(input.limit, 25, 100) as usize;
    let min_millis = input.min_minutes.unwrap_or(0).max(0).saturating_mul(60_000);

    let from_ms = input
        .time_window
        .from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_iso_to_ms);
    let to_ms = input
        .time_window
        .to
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_iso_to_ms);

    let target_filter = input
        .target_user_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let world_filter = input
        .world_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let empty_output = || CopresenceSummaryOutput {
        rows: Vec::new(),
        total_rows: 0,
        returned_rows: 0,
        truncated: false,
        summary: copresence_summary(&[]),
        caveats: copresence_caveats(),
    };

    let (friend_ids, excluded_stranger_ids, leaves) = db.with_store(|store| {
        let friend_ids = if !owner.is_empty() {
            FriendsRepo::new(store).current_id_set(owner)?
        } else {
            BTreeSet::new()
        };

        let mut excluded = HashSet::new();
        if input.audience == CopresenceAudience::Strangers {
            if owner.is_empty() {
                return Ok((friend_ids, excluded, Vec::new()));
            }
            for uid in &friend_ids {
                excluded.insert(uid.clone());
            }
            for (_, rec) in store.scan_prefix_typed::<FriendLogEventRecord>(
                Partition::Friends,
                tagged_ts_prefix(b'h', owner),
            )? {
                if rec.event_type == "Friend" || rec.event_type == "Unfriend" {
                    excluded.insert(rec.user_id);
                }
            }
            for rec in LocalModerationRepo::new(store).list(owner)? {
                if rec.block {
                    excluded.insert(rec.user_id);
                }
            }
        }

        let owners: Vec<&str> = if owner.is_empty() {
            vec![""]
        } else {
            vec![owner, ""]
        };
        let repo = GameLogRepo::new(store);
        let mut leaves = Vec::new();
        for scope in owners {
            leaves.extend(repo.scan_leave_rollups(scope, None, None)?);
        }
        Ok((friend_ids, excluded, leaves))
    })?;

    if input.audience == CopresenceAudience::Strangers && owner.is_empty() {
        return Ok(empty_output());
    }
    if input.audience == CopresenceAudience::Friends && !owner.is_empty() && friend_ids.is_empty() {
        return Ok(empty_output());
    }

    #[derive(Default)]
    struct Acc {
        user_id: String,
        display_name: String,
        latest_at: String,
        world_id: Option<String>,
        total_millis: i64,
        days: BTreeSet<String>,
        locations: BTreeSet<String>,
        last_seen_together: String,
        access_millis: BTreeMap<String, i64>,
    }

    let mut groups = BTreeMap::<(String, Option<String>), Acc>::new();
    for leave in leaves {
        let leave_ms = (leave.created_at_ms / 1000) * 1000;
        let duration = leave.time_ms.max(0);
        let enter_ms = leave_ms.saturating_sub(duration as u64);

        if let Some(f) = from_ms {
            if leave_ms <= f {
                continue;
            }
        }
        if let Some(t) = to_ms {
            if enter_ms >= t {
                continue;
            }
        }
        let clipped_start = from_ms.map_or(enter_ms, |f| enter_ms.max(f));
        let clipped_end = to_ms.map_or(leave_ms, |t| leave_ms.min(t));
        let clipped_ms = if from_ms.is_none() && to_ms.is_none() {
            duration
        } else if clipped_end <= clipped_start {
            0
        } else {
            (clipped_end - clipped_start) as i64
        };

        if !owner.is_empty() && leave.user_id == owner {
            continue;
        }
        if let Some(target) = target_filter {
            if leave.user_id != target {
                continue;
            }
        }
        if let Some(world) = world_filter {
            let matches_world = leave.location == world
                || leave
                    .location
                    .strip_prefix(world)
                    .is_some_and(|rest| rest.starts_with(':'));
            if !matches_world {
                continue;
            }
        }
        match input.audience {
            CopresenceAudience::Everyone => {}
            CopresenceAudience::Friends if !owner.is_empty() => {
                if !friend_ids.contains(&leave.user_id) {
                    continue;
                }
            }
            CopresenceAudience::Friends => {}
            CopresenceAudience::Strangers => {
                if leave.user_id.trim().is_empty() || excluded_stranger_ids.contains(&leave.user_id)
                {
                    continue;
                }
            }
        }
        if leave.user_id.trim().is_empty() && leave.display_name.trim().is_empty() {
            continue;
        }

        let group_key = if !leave.user_id.trim().is_empty() {
            leave.user_id.clone()
        } else {
            format!("name:{}", leave.display_name)
        };
        let world_id = match input.group_by {
            CopresenceGroupBy::Friend => None,
            CopresenceGroupBy::FriendWorld => {
                let wid = world_id_from_location(&leave.location);
                (!wid.is_empty()).then(|| wid.to_owned())
            }
        };
        let acc = groups
            .entry((group_key, world_id.clone()))
            .or_insert_with(|| Acc {
                world_id,
                ..Acc::default()
            });
        if leave.user_id > acc.user_id {
            acc.user_id = leave.user_id.clone();
        }
        if acc.latest_at.is_empty() || leave.created_at > acc.latest_at {
            acc.latest_at = leave.created_at.clone();
            acc.display_name = leave.display_name.clone();
        }
        acc.total_millis += clipped_ms;
        if clipped_ms > 0 && leave.created_at_ms > 0 {
            acc.days
                .insert(local_day_from_ms(leave.created_at_ms, offset_minutes));
        }
        if !leave.location.is_empty() {
            acc.locations.insert(leave.location.clone());
        }
        if leave.created_at > acc.last_seen_together {
            acc.last_seen_together = leave.created_at.clone();
        }
        let bucket = normalize_access_bucket(classify_access_bucket(&leave.location));
        *acc.access_millis.entry(bucket).or_insert(0) += clipped_ms;
    }

    let mut ranked: Vec<(String, Acc)> = groups
        .into_iter()
        .filter(|(_, acc)| acc.total_millis >= min_millis)
        .map(|((gk, _), acc)| (gk, acc))
        .collect();

    ranked.sort_by(|(gk_a, a), (gk_b, b)| {
        let ord = match input.order_by {
            CopresenceOrderBy::TotalMinutes => b
                .total_millis
                .cmp(&a.total_millis)
                .then_with(|| b.days.len().cmp(&a.days.len())),
            CopresenceOrderBy::CoDays => b
                .days
                .len()
                .cmp(&a.days.len())
                .then_with(|| b.total_millis.cmp(&a.total_millis)),
        };
        ord.then_with(|| a.display_name.cmp(&b.display_name))
            .then_with(|| a.user_id.cmp(&b.user_id))
            .then_with(|| gk_a.cmp(gk_b))
            .then_with(|| a.world_id.cmp(&b.world_id))
    });

    let total_rows = ranked.len();
    ranked.truncate(limit);

    let friend_id_set = match input.audience {
        CopresenceAudience::Everyone => Some(current_friend_id_set(db, &owner_user_id)?),
        CopresenceAudience::Friends | CopresenceAudience::Strangers => None,
    };

    let mut rows = Vec::with_capacity(ranked.len());
    for (_, acc) in ranked {
        let is_friend = match &friend_id_set {
            Some(set) => !acc.user_id.is_empty() && set.contains(&acc.user_id),
            None => input.audience == CopresenceAudience::Friends,
        };
        let mut minutes_by_access = BTreeMap::new();
        for (bucket, ms) in acc.access_millis {
            let mins = millis_to_minutes(ms.max(0));
            if mins > 0 {
                minutes_by_access.insert(bucket, mins);
            }
        }
        rows.push(CopresenceSummaryRow {
            user_id: acc.user_id,
            display_name: acc.display_name,
            is_friend,
            world_id: acc.world_id,
            world_name: None,
            total_minutes: millis_to_minutes(acc.total_millis),
            co_days: acc.days.len(),
            instances: acc.locations.len(),
            last_seen_together: acc.last_seen_together,
            minutes_by_access,
        });
    }

    let world_ids: BTreeSet<String> = rows
        .iter()
        .filter_map(|r| r.world_id.clone())
        .filter(|id| !id.is_empty())
        .collect();
    if !world_ids.is_empty() {
        let world_names = world_names_for_ids(db, &owner_user_id, &world_ids)?;
        for row in &mut rows {
            if let Some(wid) = row.world_id.as_ref() {
                if let Some(name) = world_names.get(wid) {
                    row.world_name = Some(name.clone());
                }
            }
        }
    }

    let returned_rows = rows.len();
    Ok(CopresenceSummaryOutput {
        summary: copresence_summary(&rows),
        rows,
        total_rows,
        returned_rows,
        truncated: returned_rows < total_rows,
        caveats: copresence_caveats(),
    })
}

fn copresence_summary(rows: &[CopresenceSummaryRow]) -> String {
    let Some(top) = rows.first() else {
        return "No co-presence rows match this query.".into();
    };
    let mut parts = Vec::new();
    parts.push(format!(
        "You spend the most time with {} ({}, {} instance(s))",
        top.display_name,
        format_minutes(top.total_minutes),
        top.instances
    ));
    for row in rows.iter().skip(1).take(2) {
        parts.push(format!(
            "{} ({}, {} instance(s))",
            row.display_name,
            format_minutes(row.total_minutes),
            row.instances
        ));
    }
    format!("{}.", parts.join(", then "))
}
