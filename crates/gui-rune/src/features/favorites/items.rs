//! One line of a favorites page, built from whatever is known about an id.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::details::displayable;
use super::model::{self, GroupView, Src};
use crate::favorites::{self, Kind, SortValue};
use crate::i18n;
use crate::location::{location_text, parse_location};
use crate::state::State;
use crate::store::{Place, Presence};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    /// Unique on the page: `source:group:id`.
    pub key: String,
    pub id: String,
    pub src: Src,
    pub group_key: String,
    pub group_label: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub author: String,
    pub image: String,
    pub status_label: String,
    /// The person's VRChat status, for the dot.
    pub status: String,
    /// Where a friend can be joined.
    pub location: String,
    pub tags: Vec<String>,
    pub loading: bool,
    pub unavailable: bool,
    pub deleted: bool,
    pub private: bool,
    pub players: i64,
    pub order_index: Option<i64>,
    pub custom_index: Option<i64>,
    /// Friends only: 0 can be joined, 1 in game, 2 on the website, 3 offline.
    pub rank: u8,
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

/// The ids of a group, in its own order.
#[must_use]
pub fn ids_of(s: &State, kind: Kind, group: &GroupView) -> Vec<String> {
    match group.src {
        Src::All => {
            let mut groups = model::remote_groups(s, kind);
            groups.extend(model::local_groups(s, kind));
            let mut seen = HashSet::new();
            let mut ids: Vec<String> = Vec::new();
            for id in groups.iter().flat_map(|group| ids_of(s, kind, group)) {
                if seen.insert(id.clone()) {
                    ids.push(id);
                }
            }
            ids
        }
        Src::Local => s.features.favorites.local[kind as usize].members_of(&group.key).to_vec(),
        Src::History => {
            s.features.favorites.history.rows.iter().map(|row| text(row, "id")).collect()
        }
        Src::Remote => {
            let mut ids: Vec<String> = s
                .store
                .favorites
                .remote
                .values()
                .filter(|entry| model::entry_group(entry) == group.key)
                .map(|entry| text(entry, "favoriteId"))
                .filter(|id| !id.is_empty())
                .collect();
            let order = &s.features.favorites.meta.sort_order;
            ids.sort_by(|left, right| {
                let left_order = order.get(left).copied().unwrap_or(usize::MAX);
                let right_order = order.get(right).copied().unwrap_or(usize::MAX);
                left_order.cmp(&right_order).then_with(|| left.cmp(right))
            });
            ids
        }
    }
}

/// The items of one group, sorted.
#[must_use]
pub fn of_group(s: &State, kind: Kind, group: &GroupView) -> Vec<Item> {
    if group.src == Src::All {
        return every(s, kind);
    }
    if group.src == Src::History {
        let rows = &s.features.favorites.history.rows;
        let mut first_row_by_id: HashMap<&str, &Value> = HashMap::with_capacity(rows.len());
        for row in rows {
            if let Some(id) = row["id"].as_str() {
                first_row_by_id.entry(id).or_insert(row);
            }
        }
        return rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let id = text(row, "id");
                let mut item = first_row_by_id
                    .get(id.as_str())
                    .map_or_else(Item::default, |first| filled(first, Kind::Avatar));
                item.key = format!("{}:{}:{id}", group.src.key(), group.key);
                item.src = group.src;
                item.group_key.clone_from(&group.key);
                item.group_label.clone_from(&group.label);
                item.order_index = Some(at as i64);
                item.custom_index = None;
                item.id = id;
                item
            })
            .collect();
    }
    let order = &s.features.favorites.meta.sort_order;
    let custom: HashMap<&str, i64> = s.features.favorites.local[kind as usize]
        .custom
        .get(&group.key)
        .filter(|_| group.src == Src::Local)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(at, id)| (id.as_str(), at as i64))
        .collect();
    let items = ids_of(s, kind, group)
        .into_iter()
        .enumerate()
        .map(|(at, id)| {
            let mut item = match kind {
                Kind::Friend => friend(s, &id),
                _ => entity(s, kind, group.src, &id),
            };
            item.key = format!("{}:{}:{id}", group.src.key(), group.key);
            item.src = group.src;
            item.group_key.clone_from(&group.key);
            item.group_label.clone_from(&group.label);
            item.order_index = match group.src {
                Src::Remote => order.get(&id).map(|at| *at as i64),
                _ => Some(at as i64),
            };
            item.custom_index = custom.get(id.as_str()).copied();
            item.id = id;
            item
        })
        .collect();
    sorted(items, s.features.favorites.prefs.sort[kind as usize])
}

#[must_use]
pub fn sorted(mut items: Vec<Item>, sort: SortValue) -> Vec<Item> {
    items.sort_by(|left, right| {
        favorites::compare_order(
            sort,
            &left.id,
            &left.title,
            left.order_index,
            left.custom_index,
            Some(left.players),
            &right.id,
            &right.title,
            right.order_index,
            right.custom_index,
            Some(right.players),
        )
    });
    items
}

/// Every group's items that match the search, VRChat's groups first.
#[must_use]
pub fn matching(s: &State, kind: Kind, query: &str) -> Vec<Item> {
    let by_tag = kind == Kind::World && s.features.favorites.pages[kind as usize].by_tag;
    let mut groups = model::remote_groups(s, kind);
    groups.extend(model::local_groups(s, kind));
    let mut seen = HashSet::new();
    groups
        .iter()
        .flat_map(|group| of_group(s, kind, group))
        .filter(|item| matches(item, query, by_tag))
        // A friend is one person, however many groups hold them.
        .filter(|item| kind != Kind::Friend || seen.insert(item.id.clone()))
        .collect()
}

fn matches(item: &Item, query: &str, by_tag: bool) -> bool {
    if by_tag {
        return item.tags.iter().any(|tag| {
            tag.strip_prefix("author_tag_").is_some_and(|tag| tag.to_lowercase().contains(query))
        });
    }
    [&item.title, &item.subtitle, &item.description, &item.id, &item.group_label, &item.status_label]
        .iter()
        .any(|field| field.to_lowercase().contains(query))
}

fn friend(s: &State, id: &str) -> Item {
    let details = &s.features.favorites.details;
    let friend = s.store.roster.friends.get(id);
    let known = details.users.get(id);
    let mut item = Item {
        title: friend
            .map(|friend| friend.name.clone())
            .or_else(|| known.map(|user| text(user, "displayName")))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| i18n::display("view.favorites.empty.user_fallback")),
        status_label: "offline".to_owned(),
        rank: 3,
        ..Item::default()
    };
    let Some(friend) = friend else {
        if let Some(user) = known {
            item.subtitle = crate::searchpage::replace_bio_symbols(&text(user, "statusDescription"));
            item.status = text(user, "status");
            item.image = text(user, "currentAvatarThumbnailImageUrl");
        }
        return item;
    };
    item.image.clone_from(&friend.icon_url);
    item.subtitle.clone_from(&friend.status_text);
    match &friend.presence {
        Presence::Offline => {}
        Presence::Website => {
            item.status_label = "active".to_owned();
            item.rank = 2;
            item.status.clone_from(&friend.status);
        }
        Presence::InGame(place) => {
            item.status_label = "online".to_owned();
            item.rank = 1;
            item.status.clone_from(&friend.status);
            item.subtitle = match place {
                Place::Instance(tag) => {
                    item.location.clone_from(tag);
                    item.rank = 0;
                    let parsed = parse_location(tag);
                    let name = details.world_names.get(&parsed.world_id).map(String::as_str);
                    let access = access_label(tag);
                    location_text(&parsed, None, name.or(Some("\u{2026}")), &access)
                }
                Place::Private => i18n::display("location.private"),
                Place::Traveling => i18n::display("location.traveling"),
                Place::Unknown => friend.status_text.clone(),
            };
        }
    }
    item
}

fn picture(detail: &Value) -> String {
    let thumbnail = text(detail, "thumbnailImageUrl");
    if thumbnail.is_empty() { text(detail, "imageUrl") } else { thumbnail }
}

fn filled(detail: &Value, kind: Kind) -> Item {
    let name = text(detail, "name");
    let fallback = match kind {
        Kind::World => "view.favorites.empty.world_fallback",
        _ => "view.favorites.empty.avatar_fallback",
    };
    let author = text(detail, "authorName");
    Item {
        title: if name.is_empty() { i18n::display(fallback) } else { name },
        subtitle: author.clone(),
        author,
        description: text(detail, "description"),
        image: picture(detail),
        tags: detail["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tag| tag.as_str().map(str::to_owned))
            .collect(),
        players: detail["occupants"].as_i64().unwrap_or_default(),
        private: detail["releaseStatus"].as_str() == Some("private"),
        ..Item::default()
    }
}

fn entity(s: &State, kind: Kind, src: Src, id: &str) -> Item {
    let details = &s.features.favorites.details;
    let detail = details.by_id.get(id).filter(|detail| displayable(detail));
    let availability = details.availability.get(id).map(String::as_str);
    let deleted = availability == Some("deleted");
    let mut item = match detail {
        Some(detail) => filled(detail, kind),
        None if details.done.contains(id) || availability.is_some() => Item {
            title: filled(&Value::Null, kind).title,
            ..Item::default()
        },
        None => Item { loading: true, ..Item::default() },
    };
    if src == Src::Remote {
        item.deleted = deleted;
        item.unavailable = detail.is_none() && !item.loading;
        let hidden = detail.is_some_and(|it| it["releaseStatus"].as_str() == Some("hidden"));
        item.private |= match kind {
            Kind::World => !deleted && matches!(availability, Some("private" | "unverified")),
            _ => hidden,
        };
        item.private &= !deleted;
        // VRChat keeps the entry of an avatar its author hid, with nothing in it.
        if hidden && item.title == "???" {
            item.title = i18n::t("ui.favorites.hidden_avatar", "Hidden avatar");
            item.subtitle.clear();
        }
        if item.unavailable && item.subtitle.is_empty() {
            item.subtitle = i18n::display(match (kind, deleted) {
                (Kind::World, true) => "view.favorites.error.world_deleted",
                (Kind::World, false) => "view.favorites.error.world_details_unavailable",
                _ => "view.favorites.error.avatar_details_unavailable",
            });
        }
    }
    item
}

pub fn access_label(tag: &str) -> String {
    let parsed = parse_location(tag);
    crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned())
}

/// Each thing kept anywhere, once, as an item of the first group holding it.
fn every(s: &State, kind: Kind) -> Vec<Item> {
    let mut groups = model::remote_groups(s, kind);
    groups.extend(model::local_groups(s, kind));
    let mut seen = HashSet::new();
    let items = groups
        .iter()
        .flat_map(|group| of_group(s, kind, group))
        .filter(|item| seen.insert(item.id.clone()))
        .collect();
    sorted(items, s.features.favorites.prefs.sort[kind as usize])
}
