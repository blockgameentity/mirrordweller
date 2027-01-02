use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, FixedOffset, Utc};
use vrcx_0_contracts::activity_page::{ActivityJourneyCompanion, ActivityJourneyVisit};
use vrcx_0_store_fjall::repos::GameLogRepo;

use crate::activity::{activity_iso_from_ms, parse_activity_time_ms};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::player_list::world_summaries_get;
use crate::social_aggregates::current_friend_id_set;
use crate::Error;

use super::spans::{read_source_rows, read_unclosed_stays};

const COMPANION_LEAVE_GRACE_MS: i64 = 60_000;

struct CompanionLeave {
    left_ms: i64,
    time: i64,
    location: String,
    user_id: String,
    display_name: String,
}

fn owners_for(owner_user_id: &OwnerId) -> Vec<&str> {
    let owner = owner_user_id.as_str().trim();
    if owner.is_empty() {
        vec![""]
    } else {
        vec![owner, ""]
    }
}

pub fn read_journey_visits(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<ActivityJourneyVisit>, Error> {
    let mut visits = read_source_rows(db, owner_user_id, Some(from_ms), to_ms)?
        .into_iter()
        .filter_map(|row| {
            let end_ms = parse_activity_time_ms(&row.left_at)?;
            Some(ActivityJourneyVisit {
                location: row.location,
                world_id: row.world_id,
                world_name: row.world_name,
                world_image_url: String::new(),
                start_ms: end_ms.checked_sub(row.time)?,
                end_ms,
                companions: Vec::new(),
            })
        })
        .filter(|visit| visit.end_ms > from_ms && visit.start_ms < to_ms)
        .collect::<Vec<_>>();
    let (Some(first_start), Some(last_end)) = (
        visits.iter().map(|visit| visit.start_ms).min(),
        visits.iter().map(|visit| visit.end_ms).max(),
    ) else {
        return Ok(visits);
    };

    let leaves = read_companion_leaves(
        db,
        owner_user_id,
        first_start,
        last_end + COMPANION_LEAVE_GRACE_MS,
    )?;
    let friend_ids = current_friend_id_set(db, owner_user_id)?;
    let worlds = world_summaries_get(
        db,
        owner_user_id,
        visits.iter().map(|visit| visit.world_id.clone()).collect(),
    )?;
    for visit in &mut visits {
        visit.companions = fold_companions(visit, &leaves, &friend_ids);
        if let Some(world) = worlds.get(&visit.world_id) {
            visit.world_image_url = if world.thumbnail_image_url.is_empty() {
                world.image_url.clone()
            } else {
                world.thumbnail_image_url.clone()
            };
        }
    }
    Ok(visits)
}

fn fold_companions(
    visit: &ActivityJourneyVisit,
    leaves: &[CompanionLeave],
    friend_ids: &std::collections::HashSet<String>,
) -> Vec<ActivityJourneyCompanion> {
    let mut by_person: HashMap<String, ActivityJourneyCompanion> = HashMap::new();
    for leave in leaves.iter().filter(|leave| {
        leave.location == visit.location
            && leave.left_ms >= visit.start_ms
            && leave.left_ms <= visit.end_ms + COMPANION_LEAVE_GRACE_MS
            && leave.left_ms - leave.time <= visit.end_ms
    }) {
        let key = if leave.user_id.is_empty() {
            format!("name:{}", leave.display_name)
        } else {
            leave.user_id.clone()
        };
        let shared_ms = (leave.left_ms.min(visit.end_ms)
            - (leave.left_ms - leave.time).max(visit.start_ms))
        .max(0);
        let companion = by_person
            .entry(key)
            .or_insert_with(|| ActivityJourneyCompanion {
                is_friend: friend_ids.contains(&leave.user_id),
                user_id: leave.user_id.clone(),
                ..ActivityJourneyCompanion::default()
            });
        companion.display_name = leave.display_name.clone();
        companion.shared_ms += shared_ms;
    }
    let mut companions = by_person.into_values().collect::<Vec<_>>();
    companions.sort_by(|left, right| {
        right
            .shared_ms
            .cmp(&left.shared_ms)
            .then_with(|| left.display_name.cmp(&right.display_name))
    });
    companions
}

fn read_companion_leaves(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<CompanionLeave>, Error> {
    let owner = owner_user_id.as_str();
    let owners = owners_for(owner_user_id);
    let from_iso = activity_iso_from_ms(from_ms);
    let to_iso = activity_iso_from_ms(to_ms);
    db.with_store(|store| {
        let repo = GameLogRepo::new(store);
        let mut leaves = Vec::new();
        for scope in &owners {
            leaves.extend(repo.scan_leave_rollups(scope, None, None)?);
        }
        leaves.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.seq.cmp(&b.seq))
        });
        Ok(leaves
            .into_iter()
            .filter(|l| {
                l.created_at >= from_iso
                    && l.created_at <= to_iso
                    && l.user_id != owner
                    && !(l.user_id.trim().is_empty() && l.display_name.trim().is_empty())
            })
            .filter_map(|l| {
                Some(CompanionLeave {
                    left_ms: parse_activity_time_ms(&l.created_at)?,
                    time: l.time_ms.max(0),
                    location: l.location,
                    user_id: l.user_id,
                    display_name: l.display_name,
                })
            })
            .collect())
    })
}

pub fn read_journey_days(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    utc_offset_minutes: i64,
) -> Result<Vec<String>, Error> {
    let owner = owner_user_id.as_str();
    let owners = owners_for(owner_user_id);
    let offset = FixedOffset::east_opt((utc_offset_minutes as i32).saturating_mul(60))
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    let local_date = |ms: i64| {
        DateTime::<Utc>::from_timestamp_millis(ms).map(|dt| dt.with_timezone(&offset).date_naive())
    };
    db.with_store(|store| {
        let mut days = BTreeSet::new();
        let repo = GameLogRepo::new(store);
        for scope in &owners {
            for l in repo.scan_leave_rollups(scope, None, None)? {
                if l.user_id != owner || l.time_ms <= 0 {
                    continue;
                }
                let Some(end_ms) = parse_activity_time_ms(&l.created_at) else {
                    continue;
                };
                let start_ms = end_ms - l.time_ms;
                if let (Some(start), Some(end)) = (local_date(start_ms), local_date(end_ms)) {
                    days.extend(
                        start
                            .iter_days()
                            .take_while(|d| *d <= end)
                            .map(|d| d.format("%Y-%m-%d").to_string()),
                    );
                }
            }
        }
        for stay in read_unclosed_stays(store, &owners, owner, None, None)? {
            let (Some(s_ms), Some(e_ms)) = (
                parse_activity_time_ms(&stay.started_at),
                parse_activity_time_ms(&stay.last_at),
            ) else {
                continue;
            };
            if let (Some(start), Some(end)) = (local_date(s_ms), local_date(e_ms)) {
                days.extend(
                    start
                        .iter_days()
                        .take_while(|d| *d <= end)
                        .map(|d| d.format("%Y-%m-%d").to_string()),
                );
            }
        }
        Ok(days.into_iter().collect())
    })
}
