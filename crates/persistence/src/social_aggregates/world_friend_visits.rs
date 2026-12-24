use std::collections::{BTreeMap, BTreeSet};

use vrcx_0_contracts::feed::{
    WorldFriendVisitRow, WorldFriendVisitsOutput, WorldRecentFriendCountRow,
};
use vrcx_0_store_fjall::repos::{FeedKind, FeedQuery, FeedRepo, FriendsRepo};

use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

const WORLD_FRIEND_VISIT_ROW_LIMIT: usize = 100;
const WORLD_RECENT_FRIEND_COUNT_WORLD_LIMIT: usize = 100;

pub fn get_world_friend_visits(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    world_id: &str,
) -> Result<WorldFriendVisitsOutput, Error> {
    let world_id = world_id.trim();
    let owner = owner_user_id.as_str().trim();
    if !world_id.starts_with("wrld_") || owner.is_empty() {
        return Ok(WorldFriendVisitsOutput::default());
    }

    db.with_store(|store| {
        let friend_names = FriendsRepo::new(store).display_names(owner)?;
        if friend_names.is_empty() {
            return Ok(WorldFriendVisitsOutput::default());
        }
        let page = FeedRepo::new(store).query(
            owner,
            &FeedQuery {
                kinds: vec![FeedKind::Gps, FeedKind::OnlineOffline],
                limit: usize::MAX,
                ..FeedQuery::default()
            },
        )?;
        let mut by_friend = BTreeMap::<String, (String, i64, String)>::new();
        for rec in page.items {
            if rec.effective_kind() == FeedKind::OnlineOffline && rec.event_type != "Online" {
                continue;
            }
            let matches_world = rec.location == world_id
                || rec
                    .location
                    .strip_prefix(world_id)
                    .is_some_and(|rest| rest.starts_with(':'));
            if !matches_world {
                continue;
            }
            let Some(friend_name) = friend_names.get(&rec.user_id) else {
                continue;
            };
            let display_name = if friend_name.trim().is_empty() {
                rec.display_name.clone()
            } else {
                friend_name.clone()
            };
            let entry = by_friend
                .entry(rec.user_id)
                .or_insert_with(|| (display_name, 0, rec.created_at.clone()));
            entry.1 += 1;
            if rec.created_at > entry.2 {
                entry.2 = rec.created_at;
            }
        }

        let friend_count = by_friend.len() as i64;
        let mut friends: Vec<WorldFriendVisitRow> = by_friend
            .into_iter()
            .map(|(user_id, (display_name, visit_count, last_visited_at))| {
                WorldFriendVisitRow {
                    user_id,
                    display_name,
                    visit_count,
                    last_visited_at,
                }
            })
            .collect();
        friends.sort_by(|a, b| {
            b.last_visited_at
                .cmp(&a.last_visited_at)
                .then_with(|| a.user_id.cmp(&b.user_id))
        });
        friends.truncate(WORLD_FRIEND_VISIT_ROW_LIMIT);
        let last_visited_at = friends
            .first()
            .map(|r| r.last_visited_at.clone())
            .unwrap_or_default();

        Ok(WorldFriendVisitsOutput {
            friend_count,
            last_visited_at,
            friends,
        })
    })
}

pub fn get_world_recent_friend_counts(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    world_ids: &[String],
    since: &str,
) -> Result<Vec<WorldRecentFriendCountRow>, Error> {
    let owner = owner_user_id.as_str().trim();
    let wanted = world_ids
        .iter()
        .map(|w| w.trim())
        .filter(|w| w.starts_with("wrld_"))
        .take(WORLD_RECENT_FRIEND_COUNT_WORLD_LIMIT)
        .collect::<BTreeSet<_>>();
    if wanted.is_empty() || owner.is_empty() {
        return Ok(Vec::new());
    }

    db.with_store(|store| {
        let friend_ids = FriendsRepo::new(store).current_id_set(owner)?;
        if friend_ids.is_empty() {
            return Ok(Vec::new());
        }
        let page = FeedRepo::new(store).query(
            owner,
            &FeedQuery {
                kinds: vec![FeedKind::Gps, FeedKind::OnlineOffline],
                limit: usize::MAX,
                ..FeedQuery::default()
            },
        )?;
        let mut friends_by_world = BTreeMap::<&str, BTreeSet<String>>::new();
        for rec in page.items {
            if rec.created_at.as_str() < since || !rec.location.starts_with("wrld_") {
                continue;
            }
            if rec.effective_kind() == FeedKind::OnlineOffline && rec.event_type != "Online" {
                continue;
            }
            if !friend_ids.contains(&rec.user_id) {
                continue;
            }
            let wid = rec.location.split(':').next().unwrap_or_default();
            if let Some(&wanted_wid) = wanted.get(wid) {
                friends_by_world
                    .entry(wanted_wid)
                    .or_default()
                    .insert(rec.user_id);
            }
        }
        Ok(friends_by_world
            .into_iter()
            .map(|(world_id, friends)| WorldRecentFriendCountRow {
                world_id: world_id.to_owned(),
                friend_count: friends.len() as i64,
            })
            .collect())
    })
}
