use std::collections::{BTreeMap, HashSet};

use vrcx_0_store_fjall::repos::{FriendsRepo, GameLogRepo};

use crate::database::DatabaseService;
use crate::Error;

use super::caveats::fading_friends_caveats;
use super::helpers::{clamped_optional_limit, date_part, millis_to_minutes, LatestName};
use super::types::{FadingFriendRow, FadingFriendsInput, FadingFriendsOutput};

pub fn get_fading_friends(
    db: &DatabaseService,
    input: FadingFriendsInput,
) -> Result<FadingFriendsOutput, Error> {
    let owner = input.owner_user_id.as_str().trim();
    if owner.is_empty() {
        return Ok(FadingFriendsOutput {
            rows: Vec::new(),
            caveats: fading_friends_caveats(),
        });
    }

    let (friend_ids, mut leaves) = db.with_store(|store| {
        let friend_ids = FriendsRepo::new(store).current_id_set(owner)?;
        if friend_ids.is_empty() {
            return Ok((friend_ids, Vec::new()));
        }
        let repo = GameLogRepo::new(store);
        let mut leaves = repo.scan_leave_rollups(owner, None, None)?;
        leaves.extend(repo.scan_leave_rollups("", None, None)?);
        Ok((friend_ids, leaves))
    })?;

    if friend_ids.is_empty() {
        return Ok(FadingFriendsOutput {
            rows: Vec::new(),
            caveats: fading_friends_caveats(),
        });
    }

    leaves.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.seq.cmp(&b.seq))
    });

    let mut grouped: BTreeMap<String, FadingAccumulator> = BTreeMap::new();
    for leave in leaves {
        if leave.time_ms <= 0
            || leave.created_at < input.prior_from
            || leave.created_at > input.now
            || leave.user_id.trim().is_empty()
            || !friend_ids.contains(&leave.user_id)
        {
            continue;
        }
        let entry = grouped
            .entry(leave.user_id.clone())
            .or_insert_with(|| FadingAccumulator {
                user_id: leave.user_id.clone(),
                ..FadingAccumulator::default()
            });
        entry
            .latest_name
            .observe(&leave.display_name, &leave.created_at);
        let is_recent = leave.created_at >= input.pivot;
        if is_recent {
            entry.recent_millis += leave.time_ms.max(0);
            if !leave.created_at.is_empty() {
                entry.recent_days.insert(date_part(&leave.created_at));
            }
        } else {
            entry.prior_millis += leave.time_ms.max(0);
            if !leave.created_at.is_empty() {
                entry.prior_days.insert(date_part(&leave.created_at));
            }
        }
        if leave.created_at > entry.last_seen_together {
            entry.last_seen_together = leave.created_at;
        }
    }

    let min_prior_minutes = input.min_prior_minutes.unwrap_or(30).max(0);
    let mut rows = grouped
        .into_values()
        .filter_map(|entry| {
            let prior_minutes = millis_to_minutes(entry.prior_millis);
            let recent_minutes = millis_to_minutes(entry.recent_millis);
            if prior_minutes < min_prior_minutes || recent_minutes >= prior_minutes {
                return None;
            }
            let drop_percent =
                ((prior_minutes - recent_minutes) * 100 / prior_minutes).clamp(0, 100);
            Some(FadingFriendRow {
                user_id: entry.user_id,
                display_name: entry.latest_name.into_name(),
                prior_minutes,
                recent_minutes,
                prior_co_days: entry.prior_days.len(),
                recent_co_days: entry.recent_days.len(),
                drop_percent,
                last_seen_together: entry.last_seen_together,
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|left, right| {
        right
            .drop_percent
            .cmp(&left.drop_percent)
            .then_with(|| right.prior_minutes.cmp(&left.prior_minutes))
            .then_with(|| left.display_name.cmp(&right.display_name))
            .then_with(|| left.user_id.cmp(&right.user_id))
    });
    rows.truncate(clamped_optional_limit(input.limit, 25, 200) as usize);

    Ok(FadingFriendsOutput {
        rows,
        caveats: fading_friends_caveats(),
    })
}

#[derive(Clone, Debug, Default)]
struct FadingAccumulator {
    user_id: String,
    latest_name: LatestName,
    prior_millis: i64,
    recent_millis: i64,
    prior_days: HashSet<String>,
    recent_days: HashSet<String>,
    last_seen_together: String,
}
