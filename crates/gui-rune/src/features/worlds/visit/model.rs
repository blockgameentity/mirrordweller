//! Visits as plain data: who was there and when.

use crate::location::parse_location;

use super::super::util;

/// One recorded visit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Visit {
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

impl Visit {
    /// Who may enter, the number, and the group last: in a narrow list it is what gets cut.
    pub fn room(&self) -> String {
        let parsed = crate::location::parse_location(&self.location);
        let number = match parsed.instance_name.as_str() {
            "" => String::new(),
            number => format!("#{number}"),
        };
        [crate::accesstype::name(&parsed.access_type_name), number, self.group_name.clone()]
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    pub(crate) fn joined_ms(&self) -> i64 {
        util::ms(&self.created_at)
    }

    /// When the user was last seen there.
    pub(crate) fn left_ms(&self) -> i64 {
        if self.last_ts > 0 { self.last_ts } else { self.joined_ms() }
    }

    /// The day it is filed under in day mode: the one it ended on.
    pub(crate) fn day(&self) -> Option<chrono::NaiveDate> {
        util::day_of(self.left_ms())
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        self.location == other.location && self.created_at == other.created_at
    }

    /// The person or group who opened the instance, as `(is a group, id)`.
    pub(crate) fn owner(&self) -> Option<(bool, String)> {
        let parsed = parse_location(&self.location);
        match parsed.user_id.filter(|id| !id.is_empty()) {
            Some(user) => Some((false, user)),
            None => parsed.group_id.filter(|id| !id.is_empty()).map(|group| (true, group)),
        }
    }
}

/// Someone seen in an instance.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Player {
    pub user_id: String,
    pub name: String,
    pub visits: i64,
    pub joined_ms: i64,
    pub left_ms: i64,
    pub time: i64,
}

/// A `PlayersFromInstanceRows` row.
pub(crate) struct Event {
    pub row_id: i64,
    pub at_ms: i64,
    pub name: String,
    pub user_id: String,
    pub time: i64,
    pub kind: String,
}

/// A stay: one bar of the timeline.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stay {
    pub user_id: String,
    pub name: String,
    pub from_ms: i64,
    pub to_ms: i64,
}

/// One line per person: how often they came, when first, when last gone and for
/// how long altogether. The longest stay first.
pub(crate) fn players(events: &[Event]) -> Vec<Player> {
    let mut list: Vec<(String, Player)> = Vec::new();
    for event in events {
        let key = if event.user_id.is_empty() {
            format!("{}:{}", event.name, event.row_id)
        } else {
            event.user_id.clone()
        };
        let at = list.iter().position(|(known, _)| *known == key).unwrap_or_else(|| {
            let player = Player {
                user_id: event.user_id.clone(),
                name: event.name.clone(),
                joined_ms: event.at_ms,
                ..Player::default()
            };
            list.push((key, player));
            list.len() - 1
        });
        let player = &mut list[at].1;
        player.time += event.time;
        if player.name.is_empty() {
            player.name = event.name.clone();
        }
        match event.kind.as_str() {
            "OnPlayerLeft" => player.left_ms = event.at_ms,
            "OnPlayerJoined" => {
                if player.visits == 0 {
                    player.joined_ms = event.at_ms;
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
pub(crate) fn window(visit: &Visit) -> Option<(i64, i64)> {
    let start = visit.joined_ms();
    if start == 0 {
        return None;
    }
    let time = visit.time.max(0);
    let end = if visit.last_ts > 0 { visit.last_ts } else { start + time };
    let from = if time > 0 { (end - time).max(0) } else { start };
    Some((start.min(from), start.max(end)))
}

/// The timeline's bars: one's own stays, and everyone else's cut to them.
/// `rows` are `(leave time, name, user id, duration)`.
pub(crate) fn stays(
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
        .filter(|s| s.user_id == me && s.from_ms <= end + TOLERANCE && s.to_ms >= start)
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
pub(crate) fn lanes(stays: &[Stay]) -> Vec<Vec<Stay>> {
    let mut lanes: Vec<Vec<Stay>> = Vec::new();
    for stay in stays {
        match lanes.iter_mut().find(|lane| lane[0].user_id == stay.user_id) {
            Some(lane) => lane.push(stay.clone()),
            None => lanes.push(vec![stay.clone()]),
        }
    }
    lanes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(user: &str, at_ms: i64, kind: &str, time: i64) -> Event {
        Event {
            row_id: at_ms,
            at_ms,
            name: user.to_owned(),
            user_id: user.to_owned(),
            time,
            kind: kind.to_owned(),
        }
    }

    #[test]
    fn a_person_who_came_back_is_one_line_with_the_total() {
        let players = players(&[
            event("a", 100, "OnPlayerJoined", 0),
            event("a", 200, "OnPlayerLeft", 100),
            event("a", 300, "OnPlayerJoined", 0),
            event("a", 500, "OnPlayerLeft", 200),
        ]);
        assert_eq!(players.len(), 1);
        assert_eq!((players[0].visits, players[0].time), (2, 300));
        assert_eq!((players[0].joined_ms, players[0].left_ms), (100, 500));
    }

    #[test]
    fn others_are_shown_only_while_one_was_there() {
        let rows = [
            (200_000, "me".to_owned(), "me".to_owned(), 100_000),
            (400_000, "pal".to_owned(), "pal".to_owned(), 250_000),
        ];
        let stays = stays(&rows, Some((100_000, 200_000)), "me");
        assert_eq!(stays.len(), 2);
        assert_eq!((stays[1].from_ms, stays[1].to_ms), (150_000, 200_000));
    }
}
