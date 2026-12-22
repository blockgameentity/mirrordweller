//! Past instances as plain data: searching, sorting, who was there and when.

use chrono::{DateTime, Local};

use crate::location::parse_location;

/// One recorded visit.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Visit {
    pub created_at: String,
    pub location: String,
    /// Milliseconds spent there.
    pub time: i64,
    pub world_name: String,
    pub group_name: String,
    /// The log rows a person's visit is made of, which deleting it removes.
    pub events: Vec<i64>,
    pub last_ts: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Sort {
    /// As recorded.
    None,
    Creator,
    #[default]
    Date,
    Duration,
    Location,
}

/// Someone seen in an instance.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Player {
    pub user_id: String,
    pub name: String,
    pub visits: i64,
    pub joined_ms: i64,
    pub left_ms: i64,
    pub time: i64,
}

/// A `PlayersFromInstanceRows` row.
pub(super) struct PlayerEvent {
    pub row_id: i64,
    pub created_at: String,
    pub name: String,
    pub user_id: String,
    pub time: i64,
    pub kind: String,
}

/// A stay: one bar of the timeline.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stay {
    pub user_id: String,
    pub name: String,
    pub from_ms: i64,
    pub to_ms: i64,
}

pub(super) fn ms(stamp: &str) -> i64 {
    DateTime::parse_from_rfc3339(stamp).map_or(0, |time| time.timestamp_millis().max(0))
}

pub(super) fn stamp(at_ms: i64, format: &str) -> String {
    match DateTime::from_timestamp_millis(at_ms) {
        Some(time) if at_ms > 0 => time.with_timezone(&Local).format(format).to_string(),
        _ => "\u{2014}".to_owned(),
    }
}

/// The time alone on the day of `start_ms`, with the date on any other day.
pub(super) fn clock(at_ms: i64, start_ms: i64) -> String {
    let same_day = stamp(at_ms, "%Y-%m-%d") == stamp(start_ms, "%Y-%m-%d");
    stamp(at_ms, if same_day { "%H:%M:%S" } else { "%m-%d %H:%M" })
}

pub(super) fn length(time_ms: i64) -> String {
    if time_ms <= 0 {
        return "\u{2014}".to_owned();
    }
    let seconds = time_ms / 1000;
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {}s", seconds % 60)
    } else {
        format!("{seconds}s")
    }
}

/// The person or group who opened the instance, as `(is a group, id)`.
pub(super) fn owner(visit: &Visit) -> Option<(bool, String)> {
    let parsed = parse_location(&visit.location);
    match parsed.user_id.filter(|id| !id.is_empty()) {
        Some(user) => Some((false, user)),
        None => parsed.group_id.filter(|id| !id.is_empty()).map(|group| (true, group)),
    }
}

fn matches(visit: &Visit, owner_name: &str, needle: &str) -> bool {
    let owner_id = owner(visit).map(|(_, id)| id).unwrap_or_default();
    [
        &visit.created_at,
        &visit.location,
        &visit.world_name,
        &visit.group_name,
        owner_name,
        &owner_id,
    ]
    .join(" ")
    .to_lowercase()
    .contains(needle)
}

/// The indexes of the visits to draw.
pub(super) fn shown(
    visits: &[Visit],
    query: &str,
    sort: Sort,
    descending: bool,
    owner_name: impl Fn(&Visit) -> String,
) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    let mut at: Vec<usize> = (0..visits.len())
        .filter(|&i| {
            needle.is_empty() || matches(&visits[i], &owner_name(&visits[i]), &needle)
        })
        .collect();
    if sort == Sort::None {
        return at;
    }
    let place = |visit: &Visit| {
        format!("{} {} {}", visit.world_name, visit.group_name, visit.location).to_lowercase()
    };
    at.sort_by(|&a, &b| {
        let (a, b) = (&visits[a], &visits[b]);
        let order = match sort {
            Sort::Duration => a.time.cmp(&b.time),
            Sort::Location => place(a).cmp(&place(b)),
            Sort::Creator => owner_name(a).to_lowercase().cmp(&owner_name(b).to_lowercase()),
            Sort::Date | Sort::None => std::cmp::Ordering::Equal,
        };
        let order = order.then_with(|| ms(&a.created_at).cmp(&ms(&b.created_at)));
        if descending {
            order.reverse()
        } else {
            order
        }
    });
    at
}

/// One line per person: how often they came, when first, when last gone and
/// for how long altogether. The longest stay first.
pub(super) fn players(events: &[PlayerEvent]) -> Vec<Player> {
    let mut list: Vec<(String, Player)> = Vec::new();
    for event in events {
        let key = if event.user_id.is_empty() {
            format!("{}:{}", event.name, event.row_id)
        } else {
            event.user_id.clone()
        };
        let at = match list.iter().position(|(known, _)| *known == key) {
            Some(at) => at,
            None => {
                let player = Player {
                    user_id: event.user_id.clone(),
                    name: event.name.clone(),
                    joined_ms: ms(&event.created_at),
                    ..Player::default()
                };
                list.push((key, player));
                list.len() - 1
            }
        };
        let player = &mut list[at].1;
        player.time += event.time;
        if player.name.is_empty() {
            player.name = event.name.clone();
        }
        match event.kind.as_str() {
            "OnPlayerLeft" => player.left_ms = ms(&event.created_at),
            "OnPlayerJoined" => {
                if player.visits == 0 {
                    player.joined_ms = ms(&event.created_at);
                }
                player.visits += 1;
            }
            _ => {}
        }
    }
    let mut players: Vec<Player> = list
        .into_iter()
        .map(|(_, mut player)| {
            // Only the leaving was logged: count back from it.
            if player.visits == 0 && player.left_ms > 0 && player.time > 0 {
                player.joined_ms = (player.left_ms - player.time).max(0);
            }
            if player.left_ms == 0 && player.time > 0 && player.joined_ms > 0 {
                player.left_ms = player.joined_ms + player.time;
            }
            player
        })
        .collect();
    players.sort_by_key(|player| std::cmp::Reverse(player.time));
    players
}

/// When the user was in the instance.
pub(super) fn window(visit: &Visit) -> Option<(i64, i64)> {
    let start = ms(&visit.created_at);
    if start == 0 {
        return None;
    }
    let time = visit.time.max(0);
    let end = match visit.last_ts {
        last if last > 0 => last,
        _ => start + time,
    };
    let from = if time > 0 { (end - time).max(0) } else { start };
    Some((start.min(from), start.max(end)))
}

/// The timeline's bars: the user's own stays, and everyone else's cut to them.
/// `rows` are `(leave time, name, user id, duration)`.
pub(super) fn stays(
    rows: &[(i64, String, String, i64)],
    visit: Option<(i64, i64)>,
    me: &str,
) -> Vec<Stay> {
    const TOLERANCE: i64 = 60_000;
    let Some((start, end)) = visit else { return Vec::new() };
    let all: Vec<Stay> = rows
        .iter()
        .filter(|(left, _, id, time)| *left > 0 && !id.is_empty() && *time > 0)
        .map(|(left, name, id, time)| Stay {
            user_id: id.clone(),
            name: name.clone(),
            from_ms: left - time,
            to_ms: *left,
        })
        .collect();
    let mine: Vec<Stay> = all
        .iter()
        .filter(|stay| {
            stay.user_id == me && stay.from_ms <= end + TOLERANCE && stay.to_ms >= start
        })
        .cloned()
        .collect();
    if mine.is_empty() {
        return Vec::new();
    }
    let others = all.iter().filter(|stay| stay.user_id != me).flat_map(|stay| {
        mine.iter().filter_map(|own| {
            let from_ms = stay.from_ms.max(own.from_ms);
            let to_ms = stay.to_ms.min(own.to_ms);
            (to_ms > from_ms).then(|| Stay { from_ms, to_ms, ..stay.clone() })
        })
    });
    let mut stays: Vec<Stay> = mine.iter().cloned().chain(others).collect();
    stays.sort_by_key(|stay| (stay.from_ms, stay.to_ms));
    stays
}

/// The stays grouped by person, in order of first arrival.
pub(super) fn lanes(stays: Vec<Stay>) -> Vec<Vec<Stay>> {
    let mut lanes: Vec<Vec<Stay>> = Vec::new();
    for stay in stays {
        match lanes.iter_mut().find(|lane| lane[0].user_id == stay.user_id) {
            Some(lane) => lane.push(stay),
            None => lanes.push(vec![stay]),
        }
    }
    lanes
}
