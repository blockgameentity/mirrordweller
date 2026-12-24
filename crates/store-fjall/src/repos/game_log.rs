//! GameLog repository backed by [`Partition::GameLog`] (with copresence leave
//! rollups written atomically into [`Partition::Rollups`]).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::keys::{
    contains_ci, decode_ts_key_tail, parse_iso_to_ms, secondary_ts_key, secondary_ts_range,
    tagged_ts_key, tagged_ts_prefix, tagged_ts_range, tags, world_id_from_location,
};
use crate::partition::Partition;
use crate::store::{FjallStore, Result, WriteBatch};

/// GameLog table family matching VRCX-0's `gamelog_*` tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GameLogKind {
    Location,
    JoinLeave,
    PortalSpawn,
    VideoPlay,
    ResourceLoad,
    Event,
    External,
}

impl GameLogKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Location => "location",
            Self::JoinLeave => "join_leave",
            Self::PortalSpawn => "portal_spawn",
            Self::VideoPlay => "video_play",
            Self::ResourceLoad => "resource_load",
            Self::Event => "event",
            Self::External => "external",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "location" => Some(Self::Location),
            "join_leave" | "joinleave" => Some(Self::JoinLeave),
            "portal_spawn" | "portalspawn" => Some(Self::PortalSpawn),
            "video_play" | "videoplay" => Some(Self::VideoPlay),
            "resource_load" | "resourceload" => Some(Self::ResourceLoad),
            "event" => Some(Self::Event),
            "external" => Some(Self::External),
            _ => None,
        }
    }
}

/// Unified GameLog record covering all 7 `gamelog_*` tables.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameLogRecord {
    pub seq: u64,
    pub kind: Option<GameLogKind>,
    pub created_at: String,
    pub created_at_ms: u64,
    pub location: String,
    pub world_id: String,
    pub world_name: String,
    pub group_name: String,
    pub event_type: String,
    pub display_name: String,
    pub user_id: String,
    pub time_ms: i64,
    pub instance_id: String,
    pub video_url: String,
    pub video_name: String,
    pub video_id: String,
    pub resource_url: String,
    pub resource_type: String,
    pub data: String,
    pub message: String,
}

impl GameLogRecord {
    #[must_use]
    pub fn effective_kind(&self) -> GameLogKind {
        self.kind.unwrap_or(GameLogKind::Event)
    }

    #[must_use]
    pub fn effective_world_id(&self) -> &str {
        if !self.world_id.trim().is_empty() {
            self.world_id.trim()
        } else {
            world_id_from_location(&self.location)
        }
    }
}

/// Compact `OnPlayerLeft` rollup entry stored in [`Partition::Rollups`] so
/// `copresence_summary`, `fading_friends`, and `instance_activity_rows` scan
/// only leave events with zero primary lookups.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopresenceLeaveEntry {
    pub seq: u64,
    pub created_at: String,
    pub created_at_ms: u64,
    pub user_id: String,
    pub display_name: String,
    pub location: String,
    pub world_id: String,
    pub time_ms: i64,
}

/// Tag used for copresence leave rollups in [`Partition::Rollups`].
pub const ROLLUP_TAG_LEAVE: u8 = b'c';

/// A grouped instance-history event returned by [`GameLogRepo::previous_instance_history`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviousInstanceEvent {
    pub created_at: String,
    pub created_at_ms: u64,
    pub location: String,
    pub time_ms: i64,
    pub world_name: String,
    pub group_name: String,
    pub seq: u64,
    pub event_type: String,
}

/// Filter & pagination options for [`GameLogRepo::query`].
#[derive(Debug, Clone, Default)]
pub struct GameLogQuery {
    pub kinds: Vec<GameLogKind>,
    pub user_id: Option<String>,
    pub world_id: Option<String>,
    pub location: Option<String>,
    pub from_ts_ms: Option<u64>,
    pub to_ts_ms: Option<u64>,
    pub search: String,
    pub limit: usize,
}

/// Typed repository backed by [`Partition::GameLog`].
pub struct GameLogRepo<'a> {
    store: &'a FjallStore,
}

impl<'a> GameLogRepo<'a> {
    #[must_use]
    pub fn new(store: &'a FjallStore) -> Self {
        Self { store }
    }

    /// Appends a single GameLog record with all secondary indexes and rollups.
    pub fn append(&self, owner: &str, mut record: GameLogRecord) -> Result<u64> {
        if record.created_at_ms == 0 {
            record.created_at_ms = parse_iso_to_ms(&record.created_at);
        }
        if record.world_id.is_empty() && !record.location.is_empty() {
            record.world_id = world_id_from_location(&record.location).to_owned();
        }
        if record.seq == 0 {
            record.seq = self.store.next_live_seq()?;
        }
        let mut batch = self.store.batch();
        self.write_to_batch(&mut batch, owner, &record)?;
        batch.commit()?;
        Ok(record.seq)
    }

    /// Appends multiple GameLog records atomically.
    pub fn batch_append(&self, owner: &str, records: &mut [GameLogRecord]) -> Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }
        let needs_seq = records.iter().filter(|r| r.seq == 0).count();
        let mut next_counter = if needs_seq > 0 {
            self.store.alloc_live_seqs(needs_seq)?
        } else {
            0
        };
        let mut batch = self.store.batch();
        for record in records.iter_mut() {
            if record.created_at_ms == 0 {
                record.created_at_ms = parse_iso_to_ms(&record.created_at);
            }
            if record.world_id.is_empty() && !record.location.is_empty() {
                record.world_id = world_id_from_location(&record.location).to_owned();
            }
            if record.seq == 0 {
                record.seq = crate::keys::live_seq(next_counter);
                next_counter += 1;
            }
            self.write_to_batch(&mut batch, owner, record)?;
        }
        batch.commit()?;
        Ok(records.len())
    }

    /// Writes a pre-sequenced GameLog record, its secondary indexes, and any
    /// `OnPlayerLeft` copresence rollup into `batch`.
    pub(crate) fn write_to_batch(
        &self,
        batch: &mut WriteBatch<'_>,
        owner: &str,
        record: &GameLogRecord,
    ) -> Result<()> {
        let kind = record.effective_kind();
        let ts = record.created_at_ms;
        let seq = record.seq;
        let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
        batch.put_typed(Partition::GameLog, pk, record)?;

        let kk = secondary_ts_key(tags::IDX_KIND, owner, kind.as_str(), ts, seq);
        batch.put_bytes(Partition::GameLog, kk, &[])?;

        if !record.location.trim().is_empty() {
            let lk = secondary_ts_key(tags::IDX_LOCATION, owner, &record.location, ts, seq);
            batch.put_bytes(Partition::GameLog, lk, &[])?;
        }

        let wid = record.effective_world_id();
        if !wid.is_empty() {
            let wk = secondary_ts_key(tags::IDX_WORLD, owner, wid, ts, seq);
            batch.put_bytes(Partition::GameLog, wk, &[])?;
        }

        if !record.user_id.trim().is_empty() {
            let uk = secondary_ts_key(tags::IDX_USER, owner, &record.user_id, ts, seq);
            batch.put_bytes(Partition::GameLog, uk, &[])?;
        }

        if kind == GameLogKind::JoinLeave && record.event_type == "OnPlayerLeft" {
            let leave = CopresenceLeaveEntry {
                seq,
                created_at: record.created_at.clone(),
                created_at_ms: ts,
                user_id: record.user_id.clone(),
                display_name: record.display_name.clone(),
                location: record.location.clone(),
                world_id: wid.to_owned(),
                time_ms: record.time_ms.max(0),
            };
            let rk = tagged_ts_key(ROLLUP_TAG_LEAVE, owner, ts, seq);
            batch.put_typed(Partition::Rollups, rk, &leave)?;
        }
        Ok(())
    }

    /// Queries GameLog entries newest-first using the narrowest secondary index.
    pub fn query(&self, owner: &str, query: &GameLogQuery) -> Result<Vec<GameLogRecord>> {
        let limit = if query.limit == 0 { 500 } else { query.limit };
        let kind_set: BTreeSet<GameLogKind> = query.kinds.iter().copied().collect();
        let needle = query.search.trim().to_lowercase();

        let candidates: Vec<(u64, u64, Option<GameLogRecord>)> =
            if let Some(loc) = query.location.as_deref().filter(|s| !s.trim().is_empty()) {
                let range = secondary_ts_range(
                    tags::IDX_LOCATION,
                    owner,
                    loc,
                    query.from_ts_ms,
                    query.to_ts_ms,
                );
                self.store
                    .scan_range_raw(Partition::GameLog, range, None)?
                    .into_iter()
                    .filter_map(|(k, _)| decode_ts_key_tail(&k).map(|(ts, seq)| (ts, seq, None)))
                    .collect()
            } else if let Some(uid) = query.user_id.as_deref().filter(|s| !s.trim().is_empty()) {
                let range =
                    secondary_ts_range(tags::IDX_USER, owner, uid, query.from_ts_ms, query.to_ts_ms);
                self.store
                    .scan_range_raw(Partition::GameLog, range, None)?
                    .into_iter()
                    .filter_map(|(k, _)| decode_ts_key_tail(&k).map(|(ts, seq)| (ts, seq, None)))
                    .collect()
            } else if let Some(wid) = query.world_id.as_deref().filter(|s| !s.trim().is_empty()) {
                let range = secondary_ts_range(
                    tags::IDX_WORLD,
                    owner,
                    wid,
                    query.from_ts_ms,
                    query.to_ts_ms,
                );
                self.store
                    .scan_range_raw(Partition::GameLog, range, None)?
                    .into_iter()
                    .filter_map(|(k, _)| decode_ts_key_tail(&k).map(|(ts, seq)| (ts, seq, None)))
                    .collect()
            } else if kind_set.len() == 1 {
                let only_kind = *kind_set.iter().next().unwrap();
                let range = secondary_ts_range(
                    tags::IDX_KIND,
                    owner,
                    only_kind.as_str(),
                    query.from_ts_ms,
                    query.to_ts_ms,
                );
                self.store
                    .scan_range_raw(Partition::GameLog, range, None)?
                    .into_iter()
                    .filter_map(|(k, _)| decode_ts_key_tail(&k).map(|(ts, seq)| (ts, seq, None)))
                    .collect()
            } else {
                let range =
                    tagged_ts_range(tags::PRIMARY, owner, query.from_ts_ms, query.to_ts_ms);
                self.store
                    .scan_range_typed::<GameLogRecord, _, _>(Partition::GameLog, range, None)?
                    .into_iter()
                    .map(|(_, rec)| (rec.created_at_ms, rec.seq, Some(rec)))
                    .collect()
            };

        let mut out = Vec::new();
        for (ts, seq, preloaded) in candidates {
            let rec = match preloaded {
                Some(r) => r,
                None => {
                    let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
                    let Some(r) = self
                        .store
                        .get_typed::<GameLogRecord>(Partition::GameLog, pk)?
                    else {
                        continue;
                    };
                    r
                }
            };
            if !kind_set.is_empty() && !kind_set.contains(&rec.effective_kind()) {
                continue;
            }
            if let Some(uid) = query.user_id.as_deref().filter(|s| !s.trim().is_empty()) {
                if rec.user_id != uid {
                    continue;
                }
            }
            if let Some(wid) = query.world_id.as_deref().filter(|s| !s.trim().is_empty()) {
                if rec.effective_world_id() != wid {
                    continue;
                }
            }
            if let Some(loc) = query.location.as_deref().filter(|s| !s.trim().is_empty()) {
                if rec.location != loc {
                    continue;
                }
            }
            if !needle.is_empty() && !matches_gamelog_search(&rec, &needle) {
                continue;
            }
            out.push(rec);
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    /// Returns the latest world/group metadata recorded for `location`.
    pub fn latest_location_meta(
        &self,
        owner: &str,
        location: &str,
    ) -> Result<Option<GameLogRecord>> {
        let range = secondary_ts_range(tags::IDX_LOCATION, owner, location, None, None);
        for (k, _) in self.store.scan_range_raw(Partition::GameLog, range, None)? {
            if let Some((ts, seq)) = decode_ts_key_tail(&k) {
                let pk = tagged_ts_key(tags::PRIMARY, owner, ts, seq);
                if let Some(rec) = self
                    .store
                    .get_typed::<GameLogRecord>(Partition::GameLog, pk)?
                {
                    if rec.effective_kind() == GameLogKind::Location {
                        return Ok(Some(rec));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Replicates VRCX-0's `previous_instance_event_rows_query`: groups a user's
    /// join/leave events at known locations into instance sessions and returns
    /// the latest `instance_limit` sessions in chronological order.
    pub fn previous_instance_history(
        &self,
        owner: &str,
        user_id: &str,
        from_ts_ms: Option<u64>,
        to_ts_ms: Option<u64>,
        instance_limit: usize,
    ) -> Result<Vec<PreviousInstanceEvent>> {
        let uid = user_id.trim();
        if uid.is_empty() {
            return Ok(Vec::new());
        }
        let mut events = self.query(
            owner,
            &GameLogQuery {
                kinds: vec![GameLogKind::JoinLeave],
                user_id: Some(uid.to_owned()),
                from_ts_ms,
                to_ts_ms,
                limit: usize::MAX,
                ..GameLogQuery::default()
            },
        )?;
        // Sort ascending chronologically for session boundary detection.
        events.sort_by(|a, b| a.created_at_ms.cmp(&b.created_at_ms).then_with(|| a.seq.cmp(&b.seq)));

        let mut loc_meta_cache = std::collections::HashMap::<String, Option<(String, String)>>::new();
        let mut scoped = Vec::new();
        for ev in events {
            let meta = match loc_meta_cache.get(&ev.location) {
                Some(m) => m.clone(),
                None => {
                    let found = self
                        .latest_location_meta(owner, &ev.location)?
                        .map(|r| (r.world_name, r.group_name));
                    loc_meta_cache.insert(ev.location.clone(), found.clone());
                    found
                }
            };
            let Some((world_name, group_name)) = meta else {
                continue;
            };
            scoped.push(PreviousInstanceEvent {
                created_at: ev.created_at,
                created_at_ms: ev.created_at_ms,
                location: ev.location,
                time_ms: ev.time_ms,
                world_name,
                group_name,
                seq: ev.seq,
                event_type: ev.event_type,
            });
        }

        if scoped.is_empty() || instance_limit == 0 {
            return Ok(scoped);
        }

        // Partition into instance groups with the same 1-hour gap rule as VRCX-0.
        let mut group_ids = Vec::with_capacity(scoped.len());
        let mut current_group = 0usize;
        for (i, ev) in scoped.iter().enumerate() {
            if i == 0 {
                current_group = 1;
            } else {
                let prev = &scoped[i - 1];
                let gap = ev.created_at_ms.saturating_sub(prev.created_at_ms);
                let is_join_leave_pair =
                    prev.event_type == "OnPlayerJoined" && ev.event_type == "OnPlayerLeft";
                if ev.location != prev.location || (gap > 3_600_000 && !is_join_leave_pair) {
                    current_group += 1;
                }
            }
            group_ids.push(current_group);
        }

        let min_group = current_group.saturating_sub(instance_limit) + 1;
        Ok(scoped
            .into_iter()
            .zip(group_ids)
            .filter(|(_, gid)| *gid >= min_group)
            .map(|(ev, _)| ev)
            .collect())
    }

    /// Reads compact `OnPlayerLeft` rollup entries within an optional time window.
    pub fn scan_leave_rollups(
        &self,
        owner: &str,
        from_ts_ms: Option<u64>,
        to_ts_ms: Option<u64>,
    ) -> Result<Vec<CopresenceLeaveEntry>> {
        let range = tagged_ts_range(ROLLUP_TAG_LEAVE, owner, from_ts_ms, to_ts_ms);
        let rows = self
            .store
            .scan_range_typed::<CopresenceLeaveEntry, _, _>(Partition::Rollups, range, None)?;
        Ok(rows.into_iter().map(|(_, v)| v).collect())
    }

    /// Counts all GameLog entries for `owner`.
    pub fn count(&self, owner: &str) -> Result<usize> {
        self.store
            .count_prefix(Partition::GameLog, tagged_ts_prefix(tags::PRIMARY, owner))
    }
}

fn matches_gamelog_search(rec: &GameLogRecord, needle_lower: &str) -> bool {
    contains_ci(&rec.display_name, needle_lower)
        || contains_ci(&rec.user_id, needle_lower)
        || contains_ci(&rec.world_name, needle_lower)
        || contains_ci(&rec.location, needle_lower)
        || contains_ci(&rec.video_name, needle_lower)
        || contains_ci(&rec.video_url, needle_lower)
        || contains_ci(&rec.data, needle_lower)
        || contains_ci(&rec.message, needle_lower)
}
