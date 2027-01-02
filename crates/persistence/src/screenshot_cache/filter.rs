use std::collections::{HashMap, HashSet};

use chrono::{DateTime, FixedOffset, Utc};
use serde_json::Value;
use vrcx_0_core::screenshots::{
    ScreenshotFacet, ScreenshotFilter, ScreenshotLibraryImage, ScreenshotPeopleMatch,
    ScreenshotQueryResult,
};
use vrcx_0_store_fjall::{ScreenshotCacheRepo, ScreenshotFileRecord};

use super::{record_to_image, MetadataCacheDb};
use crate::Result;

fn trimmed(values: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    values
        .iter()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty() && seen.insert(*value))
        .map(str::to_string)
        .collect()
}

fn extract_players(metadata_json: Option<&str>) -> (Vec<(String, String)>, Option<String>) {
    let Some(raw) = metadata_json else {
        return (Vec::new(), None);
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) else {
        return (Vec::new(), None);
    };
    let author_id = map
        .get("author")
        .and_then(Value::as_object)
        .and_then(|author| author.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let players = map
        .get("players")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| {
                    let obj = p.as_object()?;
                    let id = obj
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let name = obj
                        .get("displayName")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    Some((id, name))
                })
                .collect()
        })
        .unwrap_or_default();
    (players, author_id)
}

fn matches_filter(
    rec: &ScreenshotFileRecord,
    players: &[(String, String)],
    filter: &ScreenshotFilter,
    world_ids: &[String],
    people: &[String],
    include_people: bool,
) -> bool {
    if let Some(from_ms) = filter.from_ms {
        if rec.captured_at_ms < from_ms {
            return false;
        }
    }
    if let Some(to_ms) = filter.to_ms {
        if rec.captured_at_ms >= to_ms {
            return false;
        }
    }
    if !world_ids.is_empty() {
        let wid = rec.world_id.as_deref().unwrap_or("");
        if !world_ids.iter().any(|w| w == wid) {
            return false;
        }
    }
    if include_people && !people.is_empty() {
        let mut matched = HashSet::new();
        for (id, _) in players {
            if people.iter().any(|p| p == id) {
                matched.insert(id.as_str());
            }
        }
        let ok = match filter.people_match {
            ScreenshotPeopleMatch::All => matched.len() == people.len(),
            ScreenshotPeopleMatch::Any => !matched.is_empty(),
        };
        if !ok {
            return false;
        }
    }
    let text = filter.text.trim();
    if !text.is_empty() {
        let needle = text.to_lowercase();
        let hit = rec
            .world_name
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(&needle)
            || rec.file_name.to_lowercase().contains(&needle)
            || rec.world_id.as_deref() == Some(text)
            || players
                .iter()
                .any(|(id, name)| id == text || name.to_lowercase().contains(&needle));
        if !hit {
            return false;
        }
    }
    true
}

impl MetadataCacheDb {
    pub fn query_screenshots_for_root(
        &self,
        root_path: &str,
        filter: &ScreenshotFilter,
        limit: Option<i64>,
    ) -> Result<ScreenshotQueryResult> {
        let mut files = ScreenshotCacheRepo::new(self.store()).list_files_for_root(root_path)?;
        files.sort_by(|a, b| {
            b.captured_at_ms
                .cmp(&a.captured_at_ms)
                .then_with(|| b.path.cmp(&a.path))
        });

        let world_ids = trimmed(&filter.world_ids);
        let people = trimmed(&filter.people);
        let max = match limit {
            Some(l) if l >= 0 => l as usize,
            _ => usize::MAX,
        };

        let mut total = 0i64;
        let mut without_people = 0i64;
        let mut images = Vec::new();
        for rec in files {
            let (players, _) = extract_players(rec.metadata_json.as_deref());
            if !people.is_empty()
                && players.is_empty()
                && matches_filter(&rec, &players, filter, &world_ids, &people, false)
            {
                without_people += 1;
            }
            if matches_filter(&rec, &players, filter, &world_ids, &people, true) {
                total += 1;
                if images.len() < max {
                    images.push(record_to_image(rec));
                }
            }
        }

        Ok(ScreenshotQueryResult {
            total,
            without_people,
            images,
        })
    }

    pub fn screenshot_people_for_root(
        &self,
        root_path: &str,
        filter: &ScreenshotFilter,
        limit: i64,
    ) -> Result<Vec<ScreenshotFacet>> {
        let files = ScreenshotCacheRepo::new(self.store()).list_files_for_root(root_path)?;
        let world_ids = trimmed(&filter.world_ids);
        let people = trimmed(&filter.people);
        let excluded: HashSet<&str> = people.iter().map(String::as_str).collect();

        let mut agg = HashMap::<String, ScreenshotFacet>::new();
        for rec in files {
            let (players, author_id) = extract_players(rec.metadata_json.as_deref());
            if !matches_filter(&rec, &players, filter, &world_ids, &people, true) {
                continue;
            }
            let author = author_id.as_deref().unwrap_or("");
            for (player_id, display_name) in players {
                if !player_id.starts_with("usr_")
                    || player_id == author
                    || excluded.contains(player_id.as_str())
                {
                    continue;
                }
                let entry = agg
                    .entry(player_id.clone())
                    .or_insert_with(|| ScreenshotFacet {
                        id: player_id,
                        name: display_name.clone(),
                        count: 0,
                        last_captured_at_ms: rec.captured_at_ms,
                        cover_path: rec.path.clone(),
                    });
                entry.count += 1;
                if rec.captured_at_ms > entry.last_captured_at_ms {
                    entry.last_captured_at_ms = rec.captured_at_ms;
                    entry.cover_path = rec.path.clone();
                }
                if entry.name.is_empty() && !display_name.is_empty() {
                    entry.name = display_name;
                }
            }
        }

        let mut out: Vec<ScreenshotFacet> = agg.into_values().collect();
        out.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| b.last_captured_at_ms.cmp(&a.last_captured_at_ms))
        });
        out.truncate(limit.clamp(1, 5000) as usize);
        Ok(out)
    }

    pub fn screenshot_worlds_for_root(
        &self,
        root_path: &str,
        filter: &ScreenshotFilter,
        limit: i64,
    ) -> Result<Vec<ScreenshotFacet>> {
        let files = ScreenshotCacheRepo::new(self.store()).list_files_for_root(root_path)?;
        let world_ids = trimmed(&filter.world_ids);
        let people = trimmed(&filter.people);

        let mut agg = HashMap::<String, ScreenshotFacet>::new();
        for rec in files {
            let world_id = rec.world_id.as_deref().unwrap_or("");
            if world_id.is_empty() {
                continue;
            }
            let (players, _) = extract_players(rec.metadata_json.as_deref());
            if !matches_filter(&rec, &players, filter, &world_ids, &people, true) {
                continue;
            }
            let world_name = rec.world_name.clone().unwrap_or_default();
            let entry = agg
                .entry(world_id.to_owned())
                .or_insert_with(|| ScreenshotFacet {
                    id: world_id.to_owned(),
                    name: world_name.clone(),
                    count: 0,
                    last_captured_at_ms: rec.captured_at_ms,
                    cover_path: rec.path.clone(),
                });
            entry.count += 1;
            if rec.captured_at_ms > entry.last_captured_at_ms {
                entry.last_captured_at_ms = rec.captured_at_ms;
                entry.cover_path = rec.path.clone();
            }
            if entry.name.is_empty() && !world_name.is_empty() {
                entry.name = world_name;
            }
        }

        let mut out: Vec<ScreenshotFacet> = agg.into_values().collect();
        out.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| b.last_captured_at_ms.cmp(&a.last_captured_at_ms))
        });
        out.truncate(limit.clamp(1, 5000) as usize);
        Ok(out)
    }

    pub fn screenshot_months_for_root(
        &self,
        root_path: &str,
        filter: &ScreenshotFilter,
        utc_offset_minutes: i64,
        limit: i64,
    ) -> Result<Vec<ScreenshotFacet>> {
        let files = ScreenshotCacheRepo::new(self.store()).list_files_for_root(root_path)?;
        let world_ids = trimmed(&filter.world_ids);
        let people = trimmed(&filter.people);
        let offset_secs = (utc_offset_minutes as i32).saturating_mul(60);
        let offset =
            FixedOffset::east_opt(offset_secs).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());

        let mut agg = HashMap::<String, ScreenshotFacet>::new();
        for rec in files {
            if rec.captured_at_ms <= 0 {
                continue;
            }
            let (players, _) = extract_players(rec.metadata_json.as_deref());
            if !matches_filter(&rec, &players, filter, &world_ids, &people, true) {
                continue;
            }
            let Some(dt) = DateTime::<Utc>::from_timestamp_millis(rec.captured_at_ms) else {
                continue;
            };
            let month = dt.with_timezone(&offset).format("%Y-%m").to_string();
            let entry = agg.entry(month.clone()).or_insert_with(|| ScreenshotFacet {
                id: month,
                name: String::new(),
                count: 0,
                last_captured_at_ms: rec.captured_at_ms,
                cover_path: rec.path.clone(),
            });
            entry.count += 1;
            if rec.captured_at_ms > entry.last_captured_at_ms {
                entry.last_captured_at_ms = rec.captured_at_ms;
                entry.cover_path = rec.path.clone();
            }
        }

        let mut out: Vec<ScreenshotFacet> = agg.into_values().collect();
        out.sort_by(|a, b| b.id.cmp(&a.id));
        out.truncate(limit.clamp(1, 5000) as usize);
        Ok(out)
    }

    pub fn screenshots_by_file_names_for_root(
        &self,
        root_path: &str,
        file_names: &[String],
    ) -> Result<Vec<ScreenshotLibraryImage>> {
        let names: HashSet<String> = trimmed(file_names).into_iter().collect();
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let mut files: Vec<ScreenshotFileRecord> = ScreenshotCacheRepo::new(self.store())
            .list_files_for_root(root_path)?
            .into_iter()
            .filter(|rec| names.contains(&rec.file_name))
            .collect();
        files.sort_by(|a, b| {
            b.captured_at_ms
                .cmp(&a.captured_at_ms)
                .then_with(|| b.path.cmp(&a.path))
        });
        let mut seen = HashSet::new();
        files.retain(|rec| seen.insert(rec.file_name.clone()));
        Ok(files.into_iter().map(record_to_image).collect())
    }
}
