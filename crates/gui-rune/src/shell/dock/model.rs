//! What the friends list shows: who goes under which heading, and in what order.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::prefs::{Prefs, Sort};
use crate::shell::slice::OpenSections;

/// Where a person is, as the list sorts and groups it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    Online,
    Website,
    #[default]
    Offline,
}

/// The facts about one person the list needs.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub id: String,
    /// The name, lowercased, for sorting and filtering.
    pub lower: String,
    pub username: String,
    pub status: String,
    pub kind: Kind,
    /// A location tag, `private`, `traveling` or empty.
    pub location: String,
    /// Where someone travelling is going.
    pub destination: String,
    pub since_ms: Option<i64>,
    pub last_login: String,
    pub last_activity: String,
    pub last_seen: String,
}

impl Facts {
    /// The instance this person can be grouped under.
    #[must_use]
    pub fn instance(&self) -> Option<&str> {
        (self.kind == Kind::Online && crate::location::is_real_instance(&self.location))
            .then_some(self.location.as_str())
    }
}

/// A favourite group of friends, VRChat's or a local one.
#[derive(Debug, Clone, Default)]
pub struct FavoriteSet {
    /// `group_0`, or `local:<name>`.
    pub key: String,
    pub label: String,
    pub ids: Vec<String>,
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Section { key: &'static str, count: Option<usize>, open: bool },
    FavoriteGroup { label: String, count: usize },
    Instance { location: String, count: usize, current: bool },
    Friend { id: String, section: String, grouped: bool, me: bool },
    Message(&'static str),
}

impl Row {
    /// A key that stays with the row as the list changes around it.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Section { key, .. } => format!("section-{key}"),
            Self::FavoriteGroup { label, .. } => format!("fav-{label}"),
            Self::Instance { location, .. } => format!("instance-{location}"),
            Self::Friend { id, section, .. } => format!("friend-{section}-{id}"),
            Self::Message(text) => format!("message-{text}"),
        }
    }
}

fn status_rank(status: &str) -> u8 {
    crate::presence::status_from_value(status).map_or(4, crate::presence::Status::sort_rank)
}

fn compare_one(sort: Sort, a: &Facts, b: &Facts) -> Ordering {
    match sort {
        Sort::Alphabetical => a.lower.cmp(&b.lower),
        Sort::Status => (a.kind == Kind::Offline)
            .cmp(&(b.kind == Kind::Offline))
            .then_with(|| status_rank(&a.status).cmp(&status_rank(&b.status))),
        Sort::PrivateToBottom => (a.location == "private").cmp(&(b.location == "private")),
        // Newest first; ISO timestamps order as text.
        Sort::LastActive => {
            if a.kind == Kind::Online && b.kind == Kind::Online {
                b.last_login.cmp(&a.last_login)
            } else {
                b.last_activity.cmp(&a.last_activity)
            }
        }
        Sort::LastSeen => a
            .last_seen
            .is_empty()
            .cmp(&b.last_seen.is_empty())
            .then_with(|| b.last_seen.cmp(&a.last_seen)),
        Sort::TimeInInstance => {
            if a.kind != Kind::Online || b.kind != Kind::Online {
                return Ordering::Equal;
            }
            let traveling = |f: &Facts| f.location == "traveling";
            traveling(a).cmp(&traveling(b)).then_with(|| {
                // Whoever has stayed longest comes first.
                match (a.since_ms, b.since_ms) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    _ => Ordering::Equal,
                }
            })
        }
        Sort::Location => {
            fn place(f: &Facts) -> &str {
                if f.kind == Kind::Online { f.location.as_str() } else { "" }
            }
            place(a).cmp(place(b))
        }
    }
}

pub fn sort(people: &mut [&Facts], sorts: &[Option<Sort>; 3]) {
    people.sort_by(|a, b| {
        sorts
            .iter()
            .flatten()
            .map(|sort| compare_one(*sort, a, b))
            .find(|order| *order != Ordering::Equal)
            .unwrap_or_else(|| a.id.cmp(&b.id))
    });
}

/// The website list leads with the people who want company.
fn sort_active(people: &mut [&Facts], sorts: &[Option<Sort>; 3]) {
    sort(people, sorts);
    let rank = |f: &Facts| match f.status.as_str() {
        "join me" => 0,
        "ask me" => 2,
        "busy" => 3,
        _ => 1,
    };
    people.sort_by_key(|f| rank(f));
}

/// Everything the rows are built from.
pub struct Input<'a> {
    pub people: &'a [Facts],
    pub me: Option<&'a Facts>,
    pub prefs: &'a Prefs,
    pub open: &'a OpenSections,
    /// Every favourite group, in the order React lists them.
    pub favorites: &'a [FavoriteSet],
    /// The location the signed-in user is in, and who the game saw there.
    pub my_location: &'a str,
    pub in_my_room: &'a HashSet<String>,
    /// Lowercased.
    pub query: &'a str,
    /// A favourite-collection tab: only these people.
    pub only: Option<&'a HashSet<String>>,
}

fn friend_row(f: &Facts, section: &str, grouped: bool, me: bool) -> Row {
    Row::Friend { id: f.id.clone(), section: section.to_owned(), grouped, me }
}

/// Instances with friends in them, the busiest first.
fn same_instance<'a>(input: &Input<'a>, people: &[&'a Facts]) -> Vec<(String, Vec<&'a Facts>, bool)> {
    let mut groups: Vec<(String, Vec<&Facts>)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut sorted = people.to_vec();
    sort(&mut sorted, &input.prefs.sorts);
    for f in sorted {
        if f.kind != Kind::Online {
            continue;
        }
        let bound = (f.location == "traveling"
            && crate::location::is_real_instance(&f.destination))
        .then_some(f.destination.as_str());
        let location = f.instance().or(bound).map(str::to_owned).or_else(|| {
            (crate::location::is_real_instance(input.my_location)
                && input.in_my_room.contains(&f.id))
            .then(|| input.my_location.to_owned())
        });
        let Some(location) = location else { continue };
        let at = *index.entry(location.clone()).or_insert_with(|| {
            groups.push((location, Vec::new()));
            groups.len() - 1
        });
        groups[at].1.push(f);
    }
    let mut out: Vec<_> = groups
        .into_iter()
        .filter_map(|(location, members)| {
            let current = !input.my_location.is_empty() && location == input.my_location;
            // In the user's own instance one friend is company enough.
            let wanted = if current && input.me.is_some() { 1 } else { 2 };
            (members.len() >= wanted).then_some((location, members, current))
        })
        .collect();
    out.sort_by_key(|group| std::cmp::Reverse(group.1.len()));
    out
}

/// The favourite ids the user chose to see at the top.
fn chosen<'a>(input: &Input<'a>) -> (Vec<&'a FavoriteSet>, HashSet<&'a str>) {
    let order = &input.prefs.group_order;
    let mut sets: Vec<&FavoriteSet> = input
        .favorites
        .iter()
        .filter(|set| {
            input.prefs.favorite_groups.is_empty() || input.prefs.favorite_groups.contains(&set.key)
        })
        .collect();
    sets.sort_by_key(|set| order.iter().position(|key| *key == set.key).unwrap_or(usize::MAX));
    let ids = sets.iter().flat_map(|set| set.ids.iter().map(String::as_str)).collect();
    (sets, ids)
}

#[must_use]
pub fn build(input: &Input<'_>) -> Vec<Row> {
    let matches = |f: &Facts| {
        input.query.is_empty() || f.lower.contains(input.query) || f.username.contains(input.query)
    };
    let shown: Vec<&Facts> = input
        .people
        .iter()
        .filter(|f| input.only.is_none_or(|only| only.contains(&f.id)) && matches(f))
        .collect();
    if shown.is_empty() {
        if !input.query.is_empty() {
            return vec![Row::Message("side_panel.filter_no_results")];
        }
        if input.only.is_some() {
            return vec![Row::Message("side_panel.settings.custom_tabs.empty_favorite_collection")];
        }
    }
    let prefs = input.prefs;
    let groups = if prefs.group_by_instance { same_instance(input, &shown) } else { Vec::new() };
    let hidden: HashSet<&str> = if prefs.hide_grouped {
        groups.iter().flat_map(|(_, members, _)| members.iter().map(|f| f.id.as_str())).collect()
    } else {
        HashSet::new()
    };
    let (sets, favorite_ids) = chosen(input);
    let collection = input.only.is_some();
    let section = |kind: Kind| -> Vec<&Facts> {
        shown
            .iter()
            .copied()
            .filter(|f| f.kind == kind && !hidden.contains(f.id.as_str()))
            .collect()
    };
    let mut rows = Vec::new();

    let mut instance_rows = Vec::new();
    if !groups.is_empty() {
        let open = input.open.same_instance;
        instance_rows.push(Row::Section { key: "sameInstance", count: None, open });
        for (location, members, current) in groups.iter().filter(|_| open) {
            let me = input.me.filter(|_| *current);
            instance_rows.push(Row::Instance {
                location: location.clone(),
                count: members.len() + usize::from(me.is_some()),
                current: *current,
            });
            if let Some(me) = me {
                instance_rows.push(friend_row(me, location, true, true));
            }
            instance_rows.extend(members.iter().map(|f| friend_row(f, location, true, false)));
        }
    }

    let mut favorite_rows = Vec::new();
    let mut favorites: Vec<&Facts> = section(Kind::Online)
        .into_iter()
        .filter(|f| !collection && favorite_ids.contains(f.id.as_str()))
        .collect();
    if !favorites.is_empty() {
        sort(&mut favorites, &prefs.sorts);
        let open = input.open.favorites;
        favorite_rows.push(Row::Section { key: "favorites", count: Some(favorites.len()), open });
        if open && prefs.split_favorites {
            let by_id: HashMap<&str, &Facts> =
                favorites.iter().map(|f| (f.id.as_str(), *f)).collect();
            let mut seen = HashSet::new();
            for set in &sets {
                let mut members: Vec<&Facts> =
                    set.ids.iter().filter_map(|id| by_id.get(id.as_str()).copied()).collect();
                if members.is_empty() {
                    continue;
                }
                sort(&mut members, &prefs.sorts);
                seen.extend(members.iter().map(|f| f.id.as_str()));
                favorite_rows
                    .push(Row::FavoriteGroup { label: set.label.clone(), count: members.len() });
                favorite_rows.extend(members.iter().map(|f| friend_row(f, &set.key, false, false)));
            }
            let rest = favorites.iter().filter(|f| !seen.contains(f.id.as_str()));
            favorite_rows.extend(rest.map(|f| friend_row(f, "ungrouped", false, false)));
        } else if open {
            favorite_rows.extend(favorites.iter().map(|f| friend_row(f, "favorites", false, false)));
        }
    }

    if prefs.instance_above {
        rows.append(&mut instance_rows);
        rows.append(&mut favorite_rows);
    } else {
        rows.append(&mut favorite_rows);
        rows.append(&mut instance_rows);
    }

    let excluded: HashSet<&str> = if collection {
        HashSet::new()
    } else if prefs.favorite_groups.is_empty() {
        input.favorites.iter().flat_map(|set| set.ids.iter().map(String::as_str)).collect()
    } else {
        favorite_ids.clone()
    };
    let tail = [
        ("online", Kind::Online, input.open.online),
        ("active", Kind::Website, input.open.active),
        ("offline", Kind::Offline, input.open.offline),
    ];
    for (key, kind, open) in tail {
        let mut people = section(kind);
        if kind == Kind::Online {
            people.retain(|f| !excluded.contains(f.id.as_str()));
        }
        rows.push(Row::Section { key, count: Some(people.len()), open });
        if open {
            if kind == Kind::Website {
                sort_active(&mut people, &prefs.sorts);
            } else {
                sort(&mut people, &prefs.sorts);
            }
            rows.extend(people.iter().map(|f| friend_row(f, key, false, false)));
        }
    }
    rows
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
