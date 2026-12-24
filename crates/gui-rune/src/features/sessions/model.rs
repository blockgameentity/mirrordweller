//! What a recorded entry or visit says: its text, what can be done with it, and
//! the sums a visit's heading shows.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use vrcx_0_application_game::{GameLogSessionDto, GameLogSessionEventDto};
use vrcx_0_contracts::game_log_query::GameLogRowOutput;

use crate::gamelog::{DurationRow, build_duration_details};
use crate::location::parse_location;

/// Every kind the table can show.
pub const KINDS: [&str; 9] = [
    "Location",
    "OnPlayerJoined",
    "OnPlayerLeft",
    "PortalSpawn",
    "VideoPlay",
    "Event",
    "External",
    "StringLoad",
    "ImageLoad",
];

/// The kinds that appear inside a visit.
pub const SESSION_KINDS: [&str; 3] = ["OnPlayerJoined", "OnPlayerLeft", "VideoPlay"];

/// How many of the newest visits a live change re-reads.
pub const HEAD_LIMIT: usize = 3;

fn trimmed(value: &Option<String>) -> String {
    value.as_deref().unwrap_or_default().trim().to_owned()
}

fn first_of(values: &[&Option<String>]) -> String {
    values.iter().map(|value| trimmed(value)).find(|value| !value.is_empty()).unwrap_or_default()
}

/// The words of a row's detail cell.
pub fn detail(row: &GameLogRowOutput) -> String {
    match row.r#type.as_str() {
        "Location" => first_of(&[&row.world_name, &row.location]),
        "PortalSpawn" => first_of(&[&row.world_name, &row.instance_id]),
        "OnPlayerJoined" | "OnPlayerLeft" | "Notification" => String::new(),
        "VideoPlay" => {
            let label = first_of(&[&row.video_name, &row.video_url]);
            match trimmed(&row.video_id) {
                id if id.is_empty() => label,
                id => format!("{id}: {label}"),
            }
        }
        "Event" => trimmed(&row.data),
        "External" => trimmed(&row.message),
        "StringLoad" | "ImageLoad" => trimmed(&row.resource_url),
        _ => first_of(&[&row.message, &row.data, &row.location]),
    }
}

/// The instance or world a row points at.
pub fn world_target(row: &GameLogRowOutput) -> String {
    let has_world = |value: &str| !parse_location(value).world_id.is_empty();
    if row.r#type == "PortalSpawn" {
        let portal = first_of(&[&row.instance_id, &row.location]);
        if has_world(&portal) {
            return portal;
        }
    }
    let direct = trimmed(&row.location);
    if has_world(&direct) {
        return direct;
    }
    let world = trimmed(&row.world_id);
    if !world.is_empty() {
        return world;
    }
    let instance = trimmed(&row.instance_id);
    if has_world(&instance) { instance } else { String::new() }
}

pub fn world_id(row: &GameLogRowOutput) -> String {
    let id = parse_location(&world_target(row)).world_id;
    if id.is_empty() { trimmed(&row.world_id) } else { id }
}

/// A link a video entry offers, or nothing for players that have none.
pub fn video_link(video_id: &str, video_name: &str, video_url: &str) -> String {
    if video_id == "LSMedia" || (video_id == "PopcornPalace" && video_url == video_name) {
        return String::new();
    }
    video_url.trim().to_owned()
}

/// The link a row can open in the browser.
pub fn external_link(row: &GameLogRowOutput) -> String {
    match row.r#type.as_str() {
        "VideoPlay" => video_link(
            &trimmed(&row.video_id),
            &trimmed(&row.video_name),
            &trimmed(&row.video_url),
        ),
        "StringLoad" | "ImageLoad" => trimmed(&row.resource_url),
        _ => String::new(),
    }
}

/// What "Copy" puts on the clipboard.
pub fn copy_text(row: &GameLogRowOutput) -> String {
    match row.r#type.as_str() {
        "OnPlayerJoined" | "OnPlayerLeft" | "Notification" => String::new(),
        "Event" => trimmed(&row.data),
        "VideoPlay" => first_of(&[&row.video_url, &row.video_name, &row.data]),
        "StringLoad" | "ImageLoad" => trimmed(&row.resource_url),
        _ => first_of(&[&row.data, &row.message]),
    }
}

/// Only what the store knows how to remove: visits and arrivals stay.
pub fn can_delete(row: &GameLogRowOutput) -> bool {
    matches!(
        row.r#type.as_str(),
        "VideoPlay" | "Event" | "External" | "StringLoad" | "ImageLoad"
    )
}

/// Identifies a row across reloads.
pub fn row_key(row: &GameLogRowOutput) -> String {
    format!("{}:{}:{}", row.r#type, row.row_id, row.created_at)
}

pub fn session_key(session: &GameLogSessionDto) -> String {
    format!(
        "{}:{}:{}",
        session.id.map_or_else(String::new, |id| id.to_string()),
        session.created_at,
        session.location
    )
}

pub fn millis(value: &str) -> i64 {
    crate::iso::parse_millis(value).unwrap_or(0)
}

pub fn is_join(kind: &str) -> bool {
    matches!(kind, "OnPlayerJoined" | "JoinGroup")
}

/// The kind a filter knows an event by.
pub fn filter_kind(kind: &str) -> &str {
    crate::gamelog::resolve_filter_type(kind)
}

/// Total time per player in one visit, and the longest of them.
pub fn durations(session: &GameLogSessionDto) -> (BTreeMap<String, i64>, i64) {
    let rows: Vec<DurationRow> = session
        .player_duration_rows
        .iter()
        .map(|row| DurationRow {
            display_name: row.display_name.clone(),
            user_id: row.user_id.clone(),
            time: row.time,
        })
        .collect();
    let details = build_duration_details(&rows);
    (details.duration_by_key, details.max_duration_ms)
}

pub fn duration_of(map: &BTreeMap<String, i64>, user_id: &str, name: &str) -> i64 {
    let identity = crate::gamelog::Identity {
        display_name: name.to_owned(),
        user_id: user_id.to_owned(),
    };
    crate::gamelog::session_player_duration(map, Some(&identity))
}

/// Somebody in an event: the person itself, or one of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub user_id: String,
    pub name: String,
    pub at: String,
}

/// Everyone an event is about.
pub fn members(event: &GameLogSessionEventDto) -> Vec<Who> {
    match &event.members {
        Some(members) if !members.is_empty() => members
            .iter()
            .map(|member| Who {
                user_id: member.user_id.trim().to_owned(),
                name: member.display_name.clone(),
                at: if member.created_at.is_empty() {
                    event.created_at.clone()
                } else {
                    member.created_at.clone()
                },
            })
            .collect(),
        _ => {
            let user_id = trimmed(&event.user_id);
            let name = event.display_name.clone().unwrap_or_default();
            if user_id.is_empty() && name.is_empty() {
                Vec::new()
            } else {
                vec![Who { user_id, name, at: event.created_at.clone() }]
            }
        }
    }
}

/// How many people a group event counts.
pub fn group_count(event: &GameLogSessionEventDto) -> usize {
    match members(event).len() {
        0 => event.count.and_then(|count| usize::try_from(count).ok()).unwrap_or(0),
        count => count,
    }
}

/// What a visit's heading sums up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub first: String,
    pub last: String,
    pub players: usize,
    pub videos: i64,
}

pub fn summary(session: &GameLogSessionDto) -> Summary {
    let mut out = Summary::default();
    let mut players = BTreeSet::new();
    let mut see = |id: &str, name: &str| {
        let key = if id.is_empty() { name } else { id };
        if !key.is_empty() {
            players.insert(key.to_owned());
        }
    };
    for row in &session.player_duration_rows {
        see(&row.user_id, &row.display_name);
    }
    for event in &session.events {
        let at = millis(&event.created_at);
        if !event.created_at.is_empty() {
            if out.first.is_empty() || at < millis(&out.first) {
                out.first.clone_from(&event.created_at);
            }
            if out.last.is_empty() || at > millis(&out.last) {
                out.last.clone_from(&event.created_at);
            }
        }
        if event.type_ == "VideoPlay" {
            out.videos += event.play_count.unwrap_or(1).max(1);
            continue;
        }
        for who in members(event) {
            see(&who.user_id, &who.name);
        }
    }
    out.players = players.len();
    out
}

/// The friends who were in a visit, favourites first.
pub fn friends_in_by(
    session: &GameLogSessionDto,
    is_favorite: impl Fn(&str) -> bool,
    is_friend: impl Fn(&str) -> bool,
) -> Vec<Who> {
    let mut seen = HashSet::new();
    let mut found: Vec<Who> = session
        .events
        .iter()
        .flat_map(members)
        .filter(|who| is_friend(&who.user_id) && seen.insert(who.user_id.clone()))
        .collect();
    found.sort_by_key(|who| !is_favorite(who.user_id.as_str()));
    found
}

/// Puts a fresh read of the newest visits on top of the ones already loaded.
pub fn merge_head(
    current: &[GameLogSessionDto],
    head: &[GameLogSessionDto],
    limit: usize,
) -> Vec<GameLogSessionDto> {
    // The last of a full head may be cut off by the query, so it is not trusted.
    let trusted = if head.len() >= HEAD_LIMIT { &head[..HEAD_LIMIT - 1] } else { head };
    let Some(oldest) = trusted.last() else { return current.to_vec() };
    let order = |session: &GameLogSessionDto| (millis(&session.created_at), session.id.unwrap_or(0));
    let older = current.iter().filter(|session| order(session) < order(oldest));
    trusted.iter().chain(older).take(limit).cloned().collect()
}

/// Orders the table as its heading asks: by date, the row id breaking a tie, or
/// by type.
pub fn sort_rows(rows: &mut [GameLogRowOutput], by_type: bool, descending: bool) {
    if by_type {
        rows.sort_by(|a, b| {
            let order = a.r#type.cmp(&b.r#type);
            if descending { order.reverse() } else { order }
        });
    } else {
        rows.sort_by_cached_key(|row| (millis(&row.created_at), row.row_id));
        if descending {
            rows.reverse();
        }
    }
}
