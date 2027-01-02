//! Activity timeline, cached activity pages/buckets, and social
//! aggregates (`copresence_summary`, `fading_friends`, `world_friend_visits`,
//! `world_recent_friend_counts`) backed by [`Partition::Activity`] and
//! [`Partition::Rollups`].

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::keys::{
    access_bucket, composite_key, date_part_iso, local_day_from_ms, parse_iso_to_ms,
    tagged_entity_key, tagged_entity_prefix, tagged_ts_key, tagged_ts_range, tags,
    world_id_from_location,
};
use crate::partition::Partition;
use crate::repos::cache_entities::FriendsRepo;
use crate::repos::feed::{FeedKind, FeedQuery, FeedRepo};
use crate::repos::game_log::{GameLogKind, GameLogQuery, GameLogRepo};
use crate::store::{FjallStore, Result};

const TAG_SYNC_STATE: u8 = b's';
const TAG_SESSION: u8 = b'e';
const TAG_BUCKET_CACHE: u8 = b'b';
const TAG_PAGE_CACHE: u8 = b'p';

// ===========================================================================
// Activity cache & session records
// ===========================================================================

/// Activity sync state (`{user_prefix}_activity_sync_state_v2`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivitySyncStateRecord {
    pub user_id: String,
    pub updated_at: String,
    pub is_self: bool,
    pub source_last_created_at: String,
    pub pending_session_start_at: Option<i64>,
    pub cached_range_days: i64,
}

/// Activity session span (`{user_prefix}_activity_sessions_v2`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivitySessionRecord {
    pub session_id: u64,
    pub user_id: String,
    pub start_at: i64,
    pub end_at: i64,
    pub is_open_tail: bool,
    pub source_revision: String,
}

/// Activity bucket cache entry (`{user_prefix}_activity_bucket_cache_v2`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityBucketCacheRecord {
    pub user_id: String,
    pub target_user_id: String,
    pub range_days: i64,
    pub view_kind: String,
    pub exclude_key: String,
    pub bucket_version: i64,
    pub raw_buckets_json: String,
    pub normalized_buckets_json: String,
    pub built_from_cursor: String,
    pub summary_json: String,
    pub built_at: String,
}

/// Activity page cache entry (`{user_prefix}_activity_page_cache`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityPageCacheRecord {
    pub user_id: String,
    pub range_days: i64,
    pub payload_version: i64,
    pub built_from_cursor: String,
    pub payload_json: String,
    pub built_at: String,
}

/// Unified activity timeline item combining feed and game log events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub source: String,
    pub kind: String,
    pub created_at: String,
    pub created_at_ms: u64,
    pub user_id: String,
    pub display_name: String,
    pub world_id: String,
    pub world_name: String,
    pub location: String,
    pub time_ms: i64,
}

// ===========================================================================
// Copresence summary types
// ===========================================================================

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CopresenceAudience {
    #[default]
    Everyone,
    Friends,
    Strangers,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CopresenceGroupBy {
    #[default]
    Friend,
    FriendWorld,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CopresenceOrderBy {
    #[default]
    TotalMinutes,
    Sessions,
    LastSeen,
}

#[derive(Debug, Clone, Default)]
pub struct CopresenceSummaryQuery {
    pub owner_user_id: String,
    pub from_ts_ms: Option<u64>,
    pub to_ts_ms: Option<u64>,
    pub target_user_id: Option<String>,
    pub world_id: Option<String>,
    pub audience: CopresenceAudience,
    pub group_by: CopresenceGroupBy,
    pub order_by: CopresenceOrderBy,
    pub utc_offset_minutes: i32,
    pub min_minutes: i64,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopresenceSummaryRow {
    pub user_id: String,
    pub display_name: String,
    pub world_id: String,
    pub world_name: String,
    pub total_minutes: i64,
    pub total_millis: i64,
    pub sessions: usize,
    pub co_days: usize,
    pub last_seen_at: String,
    pub dominant_access_bucket: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopresenceSummaryOutput {
    pub rows: Vec<CopresenceSummaryRow>,
    pub total_rows: usize,
    pub returned_rows: usize,
    pub truncated: bool,
    pub total_minutes: i64,
    pub total_sessions: usize,
}

// ===========================================================================
// Fading friends types
// ===========================================================================

#[derive(Debug, Clone, Default)]
pub struct FadingFriendsQuery {
    pub owner_user_id: String,
    pub prior_from_ms: u64,
    pub pivot_ms: u64,
    pub now_ms: u64,
    pub min_prior_minutes: i64,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FadingFriendRow {
    pub user_id: String,
    pub display_name: String,
    pub prior_minutes: i64,
    pub recent_minutes: i64,
    pub prior_co_days: usize,
    pub recent_co_days: usize,
    pub drop_percent: i64,
    pub last_seen_together: String,
}

// ===========================================================================
// World friend visits types
// ===========================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldFriendVisitRow {
    pub user_id: String,
    pub display_name: String,
    pub visit_count: i64,
    pub last_visited_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldFriendVisitsOutput {
    pub friend_count: i64,
    pub last_visited_at: String,
    pub friends: Vec<WorldFriendVisitRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldRecentFriendCountRow {
    pub world_id: String,
    pub friend_count: i64,
}

// ===========================================================================
// Repository
// ===========================================================================

/// Typed repository for activity sessions, caches, unified timeline, and the
/// social aggregate queries (`copresence_summary`, `fading_friends`,
/// `world_friend_visits`, `world_recent_friend_counts`).
pub struct ActivityRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> ActivityRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    // --- Sync state ---

    pub fn upsert_sync_state(&self, owner: &str, state: &ActivitySyncStateRecord) -> Result<()> {
        self.store.put_typed(
            Partition::Activity,
            tagged_entity_key(TAG_SYNC_STATE, owner, &state.user_id),
            state,
        )
    }

    pub fn get_sync_state(
        &self,
        owner: &str,
        user_id: &str,
    ) -> Result<Option<ActivitySyncStateRecord>> {
        self.store.get_typed(
            Partition::Activity,
            tagged_entity_key(TAG_SYNC_STATE, owner, user_id),
        )
    }

    // --- Sessions ---

    pub fn upsert_session(&self, owner: &str, session: &ActivitySessionRecord) -> Result<()> {
        let ts = session.start_at.max(0) as u64;
        let key = tagged_ts_key(TAG_SESSION, owner, ts, session.session_id);
        self.store.put_typed(Partition::Activity, key, session)
    }

    pub fn list_sessions(
        &self,
        owner: &str,
        user_id: &str,
        from_ms: Option<u64>,
        to_ms: Option<u64>,
    ) -> Result<Vec<ActivitySessionRecord>> {
        let range = tagged_ts_range(TAG_SESSION, owner, from_ms, to_ms);
        let rows = self.store.scan_range_typed::<ActivitySessionRecord, _, _>(
            Partition::Activity,
            range,
            None,
        )?;
        Ok(rows
            .into_iter()
            .map(|(_, s)| s)
            .filter(|s| user_id.is_empty() || s.user_id == user_id)
            .collect())
    }

    // --- Bucket cache ---

    fn bucket_cache_key(
        owner: &str,
        user_id: &str,
        target_user_id: &str,
        range_days: i64,
        view_kind: &str,
        exclude_key: &str,
    ) -> Vec<u8> {
        let composite =
            format!("{user_id}|{target_user_id}|{range_days}|{view_kind}|{exclude_key}");
        tagged_entity_key(TAG_BUCKET_CACHE, owner, &composite)
    }

    pub fn put_bucket_cache(&self, owner: &str, rec: &ActivityBucketCacheRecord) -> Result<()> {
        let key = Self::bucket_cache_key(
            owner,
            &rec.user_id,
            &rec.target_user_id,
            rec.range_days,
            &rec.view_kind,
            &rec.exclude_key,
        );
        self.store.put_typed(Partition::Activity, key, rec)
    }

    pub fn get_bucket_cache(
        &self,
        owner: &str,
        user_id: &str,
        target_user_id: &str,
        range_days: i64,
        view_kind: &str,
        exclude_key: &str,
    ) -> Result<Option<ActivityBucketCacheRecord>> {
        let key = Self::bucket_cache_key(
            owner,
            user_id,
            target_user_id,
            range_days,
            view_kind,
            exclude_key,
        );
        self.store.get_typed(Partition::Activity, key)
    }

    // --- Page cache ---

    fn page_cache_key(owner: &str, user_id: &str, range_days: i64) -> Vec<u8> {
        composite_key(TAG_PAGE_CACHE, owner, user_id, &range_days.to_string())
    }

    pub fn put_page_cache(&self, owner: &str, rec: &ActivityPageCacheRecord) -> Result<()> {
        self.store.put_typed(
            Partition::Activity,
            Self::page_cache_key(owner, &rec.user_id, rec.range_days),
            rec,
        )
    }

    pub fn get_page_cache(
        &self,
        owner: &str,
        user_id: &str,
        range_days: i64,
    ) -> Result<Option<ActivityPageCacheRecord>> {
        self.store.get_typed(
            Partition::Activity,
            Self::page_cache_key(owner, user_id, range_days),
        )
    }

    // --- Unified timeline ---

    /// Merges feed and game log events in `[from_ts_ms, to_ts_ms]` newest-first.
    pub fn unified_timeline(
        &self,
        owner: &str,
        from_ts_ms: Option<u64>,
        to_ts_ms: Option<u64>,
        limit: usize,
    ) -> Result<Vec<TimelineEntry>> {
        let feed = FeedRepo::new(self.store).query(
            owner,
            &FeedQuery {
                from_ts_ms,
                to_ts_ms,
                limit,
                ..FeedQuery::default()
            },
        )?;
        let gamelog = GameLogRepo::new(self.store).query(
            owner,
            &GameLogQuery {
                from_ts_ms,
                to_ts_ms,
                limit,
                ..GameLogQuery::default()
            },
        )?;

        let mut merged = Vec::with_capacity(feed.items.len() + gamelog.len());
        for f in feed.items {
            let wid = world_id_from_location(&f.location).to_owned();
            merged.push(TimelineEntry {
                source: "feed".into(),
                kind: f.effective_kind().as_str().into(),
                created_at: f.created_at,
                created_at_ms: f.created_at_ms,
                user_id: f.user_id,
                display_name: f.display_name,
                world_id: wid,
                world_name: f.world_name,
                location: f.location,
                time_ms: f.time_ms,
            });
        }
        for g in gamelog {
            let wid = g.effective_world_id().to_owned();
            merged.push(TimelineEntry {
                source: "game_log".into(),
                kind: g.effective_kind().as_str().into(),
                created_at: g.created_at,
                created_at_ms: g.created_at_ms,
                user_id: g.user_id,
                display_name: g.display_name,
                world_id: wid,
                world_name: g.world_name,
                location: g.location,
                time_ms: g.time_ms,
            });
        }
        merged.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| a.source.cmp(&b.source))
        });
        merged.truncate(limit);
        Ok(merged)
    }

    // --- Social aggregates (backed by Partition::Rollups & Feed world index) ---

    /// Computes copresence summary via range scan over compact `OnPlayerLeft` rollups.
    pub fn copresence_summary(
        &self,
        query: &CopresenceSummaryQuery,
    ) -> Result<CopresenceSummaryOutput> {
        let owner = query.owner_user_id.trim();
        let limit = query.limit.unwrap_or(25).clamp(1, 100);
        let min_millis = query.min_minutes.max(0).saturating_mul(60_000);
        let friend_ids = match query.audience {
            CopresenceAudience::Everyone => BTreeSet::new(),
            CopresenceAudience::Friends | CopresenceAudience::Strangers => {
                if owner.is_empty() {
                    if matches!(query.audience, CopresenceAudience::Strangers) {
                        return Ok(CopresenceSummaryOutput::default());
                    }
                    BTreeSet::new()
                } else {
                    FriendsRepo::new(self.store).current_id_set(owner)?
                }
            }
        };
        if matches!(query.audience, CopresenceAudience::Friends)
            && !owner.is_empty()
            && friend_ids.is_empty()
        {
            return Ok(CopresenceSummaryOutput::default());
        }

        let leaves = GameLogRepo::new(self.store).scan_leave_rollups(
            owner,
            query.from_ts_ms,
            query.to_ts_ms,
        )?;
        let target_filter = query
            .target_user_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let world_filter = query
            .world_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        #[derive(Default)]
        struct Acc {
            user_id: String,
            display_name: String,
            world_id: String,
            total_millis: i64,
            sessions: usize,
            days: BTreeSet<String>,
            last_seen_at: String,
            last_seen_ms: u64,
            access_counts: BTreeMap<&'static str, usize>,
        }

        let mut groups = BTreeMap::<(String, String), Acc>::new();
        let mut world_ids = BTreeSet::new();

        for leave in leaves {
            if !owner.is_empty() && leave.user_id == owner {
                continue;
            }
            if let Some(target) = target_filter {
                if leave.user_id != target {
                    continue;
                }
            }
            if let Some(world) = world_filter {
                let wid = if leave.world_id.is_empty() {
                    world_id_from_location(&leave.location)
                } else {
                    leave.world_id.as_str()
                };
                if wid != world {
                    continue;
                }
            }
            match query.audience {
                CopresenceAudience::Everyone => {}
                CopresenceAudience::Friends if !owner.is_empty() => {
                    if !friend_ids.contains(&leave.user_id) {
                        continue;
                    }
                }
                CopresenceAudience::Strangers => {
                    if friend_ids.contains(&leave.user_id) {
                        continue;
                    }
                }
                CopresenceAudience::Friends => {}
            }

            let clipped_ms = clip_duration_ms(
                leave.created_at_ms,
                leave.time_ms.max(0),
                query.from_ts_ms,
                query.to_ts_ms,
            );
            let person_key = if !leave.user_id.trim().is_empty() {
                leave.user_id.clone()
            } else {
                format!("name:{}", leave.display_name)
            };
            let world_key = match query.group_by {
                CopresenceGroupBy::Friend => String::new(),
                CopresenceGroupBy::FriendWorld => {
                    let wid = if !leave.world_id.is_empty() {
                        leave.world_id.clone()
                    } else {
                        world_id_from_location(&leave.location).to_owned()
                    };
                    if !wid.is_empty() {
                        world_ids.insert(wid.clone());
                    }
                    wid
                }
            };
            let acc = groups
                .entry((person_key, world_key.clone()))
                .or_insert_with(|| Acc {
                    user_id: leave.user_id.clone(),
                    world_id: world_key,
                    ..Acc::default()
                });
            acc.total_millis += clipped_ms;
            acc.sessions += 1;
            if leave.created_at_ms >= acc.last_seen_ms {
                acc.last_seen_ms = leave.created_at_ms;
                acc.last_seen_at = leave.created_at.clone();
                if !leave.display_name.trim().is_empty() {
                    acc.display_name = leave.display_name.clone();
                }
            }
            if leave.created_at_ms > 0 {
                acc.days.insert(local_day_from_ms(
                    leave.created_at_ms,
                    query.utc_offset_minutes,
                ));
            }
            let bucket = access_bucket(&leave.location);
            *acc.access_counts.entry(bucket).or_insert(0) += 1;
        }

        // Resolve world names for grouped world rows using the gamelog location index.
        let mut world_names = BTreeMap::new();
        if !world_ids.is_empty() {
            let gamelog = GameLogRepo::new(self.store);
            for wid in &world_ids {
                if let Some(rec) = gamelog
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
                    .find(|r| !r.world_name.trim().is_empty())
                {
                    world_names.insert(wid.clone(), rec.world_name);
                }
            }
        }

        let mut rows: Vec<CopresenceSummaryRow> = groups
            .into_values()
            .filter(|acc| acc.total_millis >= min_millis)
            .map(|acc| {
                let dominant_access_bucket = acc
                    .access_counts
                    .into_iter()
                    .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
                    .map(|(k, _)| k.to_owned())
                    .unwrap_or_else(|| "unknown".into());
                let world_name = world_names.get(&acc.world_id).cloned().unwrap_or_default();
                CopresenceSummaryRow {
                    user_id: acc.user_id,
                    display_name: acc.display_name,
                    world_id: acc.world_id,
                    world_name,
                    total_minutes: acc.total_millis / 60_000,
                    total_millis: acc.total_millis,
                    sessions: acc.sessions,
                    co_days: acc.days.len(),
                    last_seen_at: acc.last_seen_at,
                    dominant_access_bucket,
                }
            })
            .collect();

        rows.sort_by(|a, b| match query.order_by {
            CopresenceOrderBy::TotalMinutes => b
                .total_millis
                .cmp(&a.total_millis)
                .then_with(|| b.last_seen_at.cmp(&a.last_seen_at)),
            CopresenceOrderBy::Sessions => b
                .sessions
                .cmp(&a.sessions)
                .then_with(|| b.total_millis.cmp(&a.total_millis)),
            CopresenceOrderBy::LastSeen => b
                .last_seen_at
                .cmp(&a.last_seen_at)
                .then_with(|| b.total_millis.cmp(&a.total_millis)),
        });

        let total_rows = rows.len();
        let total_minutes: i64 = rows.iter().map(|r| r.total_minutes).sum();
        let total_sessions: usize = rows.iter().map(|r| r.sessions).sum();
        let truncated = total_rows > limit;
        rows.truncate(limit);
        let returned_rows = rows.len();

        Ok(CopresenceSummaryOutput {
            rows,
            total_rows,
            returned_rows,
            truncated,
            total_minutes,
            total_sessions,
        })
    }

    /// Computes friends whose copresence dropped between `[prior_from_ms, pivot_ms)`
    /// and `[pivot_ms, now_ms]`.
    pub fn fading_friends(&self, query: &FadingFriendsQuery) -> Result<Vec<FadingFriendRow>> {
        let owner = query.owner_user_id.trim();
        if owner.is_empty() {
            return Ok(Vec::new());
        }
        let friend_ids = FriendsRepo::new(self.store).current_id_set(owner)?;
        if friend_ids.is_empty() {
            return Ok(Vec::new());
        }
        let leaves = GameLogRepo::new(self.store).scan_leave_rollups(
            owner,
            Some(query.prior_from_ms),
            Some(query.now_ms),
        )?;

        #[derive(Default)]
        struct Acc {
            user_id: String,
            display_name: String,
            prior_millis: i64,
            recent_millis: i64,
            prior_days: BTreeSet<String>,
            recent_days: BTreeSet<String>,
            last_seen: String,
            last_seen_ms: u64,
        }

        let mut grouped = BTreeMap::<String, Acc>::new();
        for leave in leaves {
            if leave.time_ms <= 0 || !friend_ids.contains(&leave.user_id) {
                continue;
            }
            let acc = grouped.entry(leave.user_id.clone()).or_insert_with(|| Acc {
                user_id: leave.user_id.clone(),
                ..Acc::default()
            });
            if leave.created_at_ms >= acc.last_seen_ms {
                acc.last_seen_ms = leave.created_at_ms;
                acc.last_seen = leave.created_at.clone();
                if !leave.display_name.trim().is_empty() {
                    acc.display_name = leave.display_name.clone();
                }
            }
            let day = date_part_iso(&leave.created_at);
            if leave.created_at_ms >= query.pivot_ms {
                acc.recent_millis += leave.time_ms;
                if !day.is_empty() {
                    acc.recent_days.insert(day);
                }
            } else {
                acc.prior_millis += leave.time_ms;
                if !day.is_empty() {
                    acc.prior_days.insert(day);
                }
            }
        }

        let min_prior = query.min_prior_minutes.max(0);
        let mut rows: Vec<FadingFriendRow> = grouped
            .into_values()
            .filter_map(|acc| {
                let prior_minutes = acc.prior_millis / 60_000;
                let recent_minutes = acc.recent_millis / 60_000;
                if prior_minutes < min_prior || recent_minutes >= prior_minutes {
                    return None;
                }
                let drop_percent =
                    ((prior_minutes - recent_minutes) * 100 / prior_minutes).clamp(0, 100);
                Some(FadingFriendRow {
                    user_id: acc.user_id,
                    display_name: acc.display_name,
                    prior_minutes,
                    recent_minutes,
                    prior_co_days: acc.prior_days.len(),
                    recent_co_days: acc.recent_days.len(),
                    drop_percent,
                    last_seen_together: acc.last_seen,
                })
            })
            .collect();

        rows.sort_by(|a, b| {
            b.drop_percent
                .cmp(&a.drop_percent)
                .then_with(|| b.prior_minutes.cmp(&a.prior_minutes))
                .then_with(|| a.display_name.cmp(&b.display_name))
                .then_with(|| a.user_id.cmp(&b.user_id))
        });
        rows.truncate(query.limit.unwrap_or(25).clamp(1, 200));
        Ok(rows)
    }

    /// Reads friends who have visited `world_id` using the secondary world-visit
    /// index inside [`Partition::Feed`] (zero full-table scan).
    pub fn world_friend_visits(
        &self,
        owner: &str,
        world_id: &str,
    ) -> Result<WorldFriendVisitsOutput> {
        let owner = owner.trim();
        let world_id = world_id.trim();
        if owner.is_empty() || !world_id.starts_with("wrld_") {
            return Ok(WorldFriendVisitsOutput::default());
        }
        let friend_names = FriendsRepo::new(self.store).display_names(owner)?;
        if friend_names.is_empty() {
            return Ok(WorldFriendVisitsOutput::default());
        }

        let visits = FeedRepo::new(self.store).world_visits(owner, world_id, None)?;
        let mut by_friend = BTreeMap::<String, (String, i64, String, u64)>::new();
        for visit in visits {
            let Some(friend_name) = friend_names.get(&visit.user_id) else {
                continue;
            };
            let entry = by_friend.entry(visit.user_id.clone()).or_insert_with(|| {
                let name = if friend_name.trim().is_empty() {
                    visit.display_name.clone()
                } else {
                    friend_name.clone()
                };
                (name, 0, visit.created_at.clone(), visit.created_at_ms)
            });
            entry.1 += 1;
            if visit.created_at_ms > entry.3 {
                entry.2 = visit.created_at.clone();
                entry.3 = visit.created_at_ms;
            }
        }

        let friend_count = by_friend.len() as i64;
        let mut friends: Vec<WorldFriendVisitRow> = by_friend
            .into_iter()
            .map(
                |(user_id, (display_name, visit_count, last_visited_at, _))| WorldFriendVisitRow {
                    user_id,
                    display_name,
                    visit_count,
                    last_visited_at,
                },
            )
            .collect();
        friends.sort_by(|a, b| {
            b.last_visited_at
                .cmp(&a.last_visited_at)
                .then_with(|| a.user_id.cmp(&b.user_id))
        });
        friends.truncate(100);
        let last_visited_at = friends
            .first()
            .map(|r| r.last_visited_at.clone())
            .unwrap_or_default();

        Ok(WorldFriendVisitsOutput {
            friend_count,
            last_visited_at,
            friends,
        })
    }

    /// Counts distinct current friends who visited each requested world since `since_iso`.
    pub fn world_recent_friend_counts(
        &self,
        owner: &str,
        world_ids: &[String],
        since_iso: &str,
    ) -> Result<Vec<WorldRecentFriendCountRow>> {
        let owner = owner.trim();
        if owner.is_empty() {
            return Ok(Vec::new());
        }
        let wanted: BTreeSet<&str> = world_ids
            .iter()
            .map(|w| w.trim())
            .filter(|w| w.starts_with("wrld_"))
            .take(100)
            .collect();
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let friend_ids = FriendsRepo::new(self.store).current_id_set(owner)?;
        if friend_ids.is_empty() {
            return Ok(Vec::new());
        }

        let since_ms = parse_iso_to_ms(since_iso);
        let feed = FeedRepo::new(self.store);
        let mut out = Vec::new();
        for wid in wanted {
            let visits = feed.world_visits(owner, wid, Some(since_ms))?;
            let distinct: BTreeSet<String> = visits
                .into_iter()
                .filter(|v| {
                    matches!(v.kind, FeedKind::Gps | FeedKind::OnlineOffline)
                        && friend_ids.contains(&v.user_id)
                })
                .map(|v| v.user_id)
                .collect();
            if !distinct.is_empty() {
                out.push(WorldRecentFriendCountRow {
                    world_id: wid.to_owned(),
                    friend_count: distinct.len() as i64,
                });
            }
        }
        Ok(out)
    }

    /// Lists all sync states stored for `owner`.
    pub fn list_sync_states(&self, owner: &str) -> Result<Vec<ActivitySyncStateRecord>> {
        let rows = self.store.scan_prefix_typed::<ActivitySyncStateRecord>(
            Partition::Activity,
            tagged_entity_prefix(TAG_SYNC_STATE, owner),
        )?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    /// Counts `OnPlayerLeft` rollup rows for `owner`.
    pub fn count_leave_rollups(&self, owner: &str) -> Result<usize> {
        self.store.count_prefix(
            Partition::Rollups,
            crate::keys::tagged_ts_prefix(crate::repos::game_log::ROLLUP_TAG_LEAVE, owner),
        )
    }

    /// Rebuilds the `OnPlayerLeft` copresence rollups from primary `GameLog` rows.
    pub fn rebuild_copresence_rollups(&self, owner: &str) -> Result<usize> {
        let prefix = crate::keys::tagged_ts_prefix(crate::repos::game_log::ROLLUP_TAG_LEAVE, owner);
        self.store.delete_prefix(Partition::Rollups, &prefix)?;
        let leaves = GameLogRepo::new(self.store).query(
            owner,
            &GameLogQuery {
                kinds: vec![GameLogKind::JoinLeave],
                limit: usize::MAX,
                ..GameLogQuery::default()
            },
        )?;
        let mut batch = self.store.batch();
        let mut written = 0usize;
        for rec in leaves {
            if rec.event_type != "OnPlayerLeft" {
                continue;
            }
            let wid = rec.effective_world_id().to_owned();
            let entry = crate::repos::game_log::CopresenceLeaveEntry {
                seq: rec.seq,
                created_at: rec.created_at,
                created_at_ms: rec.created_at_ms,
                user_id: rec.user_id,
                display_name: rec.display_name,
                location: rec.location,
                world_id: wid,
                time_ms: rec.time_ms.max(0),
            };
            let rk = tagged_ts_key(
                crate::repos::game_log::ROLLUP_TAG_LEAVE,
                owner,
                entry.created_at_ms,
                entry.seq,
            );
            batch.put_typed(Partition::Rollups, rk, &entry)?;
            written += 1;
        }
        batch.commit()?;
        Ok(written)
    }
}

fn clip_duration_ms(
    end_ms: u64,
    duration_ms: i64,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
) -> i64 {
    if duration_ms <= 0 {
        return 0;
    }
    let start_ms = end_ms.saturating_sub(duration_ms as u64);
    let eff_start = from_ms.map_or(start_ms, |f| start_ms.max(f));
    let eff_end = to_ms.map_or(end_ms, |t| end_ms.min(t));
    if eff_end <= eff_start {
        0
    } else {
        (eff_end - eff_start) as i64
    }
}

#[allow(dead_code)]
fn _unused_tags_marker() -> u8 {
    tags::IDX_ROLLUP
}
