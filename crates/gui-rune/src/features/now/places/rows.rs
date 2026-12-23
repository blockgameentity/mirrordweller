//! The list: what its rows are, in order. They share one height so that a long
//! list only builds what is on screen.

use std::collections::HashMap;

use super::model::{self, Bucket, Lists, Person, Section, Segment, Spot, Title};
use super::State;
use crate::features::now::info::world_name;
use crate::i18n;
use crate::state::State as App;

/// Friends on the first line of a place, and on each line after it.
const FIRST_LINE: usize = 3;
const NEXT_LINE: usize = 4;

/// A friend as a row shows them.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// The line under the name in a person cell.
    pub detail: String,
    pub favorite: bool,
    /// Entered the instance then.
    pub since_ms: Option<i64>,
    pub traveling: bool,
    pub leaving: bool,
}

#[derive(Debug, Clone)]
pub enum Item {
    Heading { key: String, title: String, count: usize, collapse: Option<bool> },
    /// A world, in the worlds view, above its instances.
    World { world_id: String, instances: usize },
    Instance { key: String, location: String, friends: Vec<Entry>, here: bool, in_world: bool },
    /// The friends who did not fit on the instance's first line.
    More { key: String, location: String, friends: Vec<Entry> },
    People { key: String, friends: Vec<Entry> },
}

impl Item {
    pub fn key(&self) -> &str {
        match self {
            Self::Heading { key, .. }
            | Self::Instance { key, .. }
            | Self::More { key, .. }
            | Self::People { key, .. } => key,
            Self::World { world_id, .. } => world_id,
        }
    }
}

fn heading(title: &Title) -> String {
    match title {
        Title::All => i18n::display("view.friends_locations.all_matching_friends"),
        Title::Together => i18n::t("ui.now.together", "Together"),
        Title::FavoriteFriends => i18n::display("view.friends_locations.favorite_friends"),
        Title::Favorites => i18n::display("view.friends_locations.favorite"),
        Title::Group(name) => name.clone(),
        Title::Others => i18n::display("view.friends_locations.other_online"),
        Title::Private => i18n::t("ui.now.private_worlds", "In private worlds"),
        Title::Website => i18n::t("ui.now.on_website", "On the website"),
        Title::Offline => i18n::display("view.friends_locations.offline"),
    }
}

fn entry(person: &Person, favorite: bool) -> Entry {
    let place = if person.pending_offline {
        i18n::display("side_panel.pending_offline")
    } else if person.traveling || person.spot == Spot::Traveling {
        i18n::display("location.traveling")
    } else if person.bucket == Bucket::Offline {
        i18n::display("location.offline")
    } else if person.bucket == Bucket::Active {
        i18n::t("ui.now.website", "Website")
    } else if person.spot == Spot::Private {
        i18n::display("location.private")
    } else {
        String::new()
    };
    let detail = [person.status_text.as_str(), place.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    Entry {
        id: person.id.clone(),
        name: person.name.clone(),
        detail,
        favorite,
        since_ms: person.since_ms,
        traveling: person.traveling,
        leaving: person.pending_offline,
    }
}

/// An instance and, when its friends need more than a line, the lines below.
fn instance(
    out: &mut Vec<Item>,
    prefix: &str,
    location: &str,
    mut friends: Vec<Entry>,
    here: bool,
    in_world: bool,
) {
    let rest = friends.split_off(friends.len().min(FIRST_LINE));
    out.push(Item::Instance {
        key: format!("{prefix}:{location}"),
        location: location.to_owned(),
        friends,
        here,
        in_world,
    });
    for (line, friends) in rest.chunks(NEXT_LINE).enumerate() {
        out.push(Item::More {
            key: format!("{prefix}:{location}:{line}"),
            location: location.to_owned(),
            friends: friends.to_vec(),
        });
    }
}

fn pairs(out: &mut Vec<Item>, prefix: &str, friends: Vec<Entry>) {
    for chunk in friends.chunks(2) {
        out.push(Item::People {
            key: format!("{prefix}:{}", chunk.first().map_or("", |friend| friend.id.as_str())),
            friends: chunk.to_vec(),
        });
    }
}

struct Build<'a> {
    state: &'a State,
    favorites: &'a model::Favorites,
    mine: String,
    /// My instance, which offers no Join wherever it is listed.
    here: String,
}

impl Build<'_> {
    fn entry(&self, person: &Person) -> Entry {
        entry(person, self.favorites.all.contains(&person.id))
    }

    fn section(&self, out: &mut Vec<Item>, section: &Section, plain: bool, top: bool) {
        let folded = section.collapsible && self.state.collapsed.contains(&section.key);
        // Website, offline and private lists are about who, not where.
        let by_place = !matches!(section.title, Title::Website | Title::Offline | Title::Private);
        let location_of = |person: &Person| {
            let location = if person.with_me && !self.mine.is_empty() {
                Some(self.mine.clone())
            } else {
                person.place().map(str::to_owned)
            };
            location.filter(|_| by_place && person.bucket != Bucket::Active)
        };
        // Whoever is in my instance already has the line at the top.
        let at_top = |person: &&Person| top && location_of(person).is_some_and(|at| at == self.mine);
        let count = section.people.iter().filter(|person| !at_top(person)).count();
        if count == 0 {
            return;
        }
        if !plain {
            out.push(Item::Heading {
                key: section.key.clone(),
                title: heading(&section.title),
                count,
                collapse: section.collapsible.then_some(folded),
            });
        }
        if folded {
            return;
        }
        let mut places: Vec<(String, Vec<Entry>)> = Vec::new();
        let mut others = Vec::new();
        for person in section.people.iter().filter(|person| !at_top(person)) {
            match location_of(person) {
                Some(location) => match places.iter_mut().find(|place| place.0 == location) {
                    Some(place) => place.1.push(self.entry(person)),
                    None => places.push((location, vec![self.entry(person)])),
                },
                None => others.push(self.entry(person)),
            }
        }
        for (location, friends) in places {
            let here = location == self.here;
            instance(out, &section.key, &location, friends, here, false);
        }
        pairs(out, &section.key, others);
    }
}

/// Everything the list shows, in order.
pub fn items(s: &App) -> Vec<Item> {
    let now = &s.features.now;
    let state = &now.places;
    let people = super::people(s);
    let favorites = super::favorites(s);
    let options = super::options(s);
    let here = super::here(s);
    let mine = super::mine(s);
    let lists = Lists::new(&people, &favorites, &options, &mine);
    let query = state.search.text.as_str();
    let build = Build { state, favorites: &favorites, mine, here: here.clone() };
    let mut out = Vec::new();

    let searching = !query.trim().is_empty();
    let top = !searching
        && !here.is_empty()
        && (now.prefs.worlds_view || state.segment == Segment::Online);
    if top && !now.prefs.worlds_view {
        let friends = people
            .iter()
            .filter(|person| {
                (person.with_me && !build.mine.is_empty())
                    || (person.bucket == Bucket::Online && person.place() == Some(here.as_str()))
            })
            .map(|person| build.entry(person))
            .collect();
        instance(&mut out, "here", &here, friends, true, false);
    }

    if now.prefs.worlds_view {
        let online: Vec<&Person> = lists
            .online
            .iter()
            .copied()
            .filter(|person| model::matches(person, query, favorites.all.contains(&person.id)))
            .collect();
        let names: HashMap<String, String> = online
            .iter()
            .filter_map(|person| person.place())
            .map(|location| {
                let id = crate::location::parse_location(location).world_id;
                (id, world_name(s, location, None))
            })
            .collect();
        let name = |id: &str| names.get(id).cloned().unwrap_or_default();
        for group in model::worlds(&online, &build.mine, name) {
            out.push(Item::World {
                world_id: group.world_id.clone(),
                instances: group.instances.len(),
            });
            for it in group.instances {
                let friends = it.people.iter().map(|person| build.entry(person)).collect();
                let at_home = it.current || it.location == here;
                instance(&mut out, "world", &it.location, friends, at_home, true);
            }
        }
        let hidden: Vec<Entry> = online
            .iter()
            .filter(|person| person.spot == Spot::Private && !person.with_me)
            .map(|person| build.entry(person))
            .collect();
        if !hidden.is_empty() {
            out.push(Item::Heading {
                key: "worlds-private".to_owned(),
                title: heading(&Title::Private),
                count: hidden.len(),
                collapse: None,
            });
            pairs(&mut out, "worlds-private", hidden);
        }
        return out;
    }

    let plain_segment = matches!(state.segment, Segment::Active | Segment::Offline);
    for section in lists.sections(state.segment, query, &favorites, &options) {
        build.section(&mut out, &section, plain_segment && !searching, top);
    }
    out
}

/// The segment counts for the filter chips.
pub fn counts(s: &App) -> [usize; 5] {
    let people = super::people(s);
    let favorites = super::favorites(s);
    let options = super::options(s);
    let lists = Lists::new(&people, &favorites, &options, &super::mine(s));
    Segment::ALL.map(|segment| lists.count(segment, &options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(count: usize) -> Vec<Entry> {
        (0..count).map(|at| Entry { id: format!("usr_{at}"), ..Entry::default() }).collect()
    }

    #[test]
    fn a_crowded_instance_wraps_onto_more_lines_and_loses_nobody() {
        let mut out = Vec::new();
        instance(&mut out, "a", "wrld_x:1", entries(9), false, false);
        let shown: usize = out
            .iter()
            .map(|item| match item {
                Item::Instance { friends, .. } | Item::More { friends, .. } => friends.len(),
                _ => 0,
            })
            .sum();
        assert_eq!((out.len(), shown), (3, 9));
    }

    #[test]
    fn my_instance_is_still_marked_when_the_list_is_filtered() {
        let mut s = App::default();
        crate::demo::fill(&mut s);
        s.features.now.live.game_running = false;
        let found = items(&s).into_iter().find_map(|item| match item {
            Item::Instance { location, friends, here: false, .. } => {
                friends.first().map(|friend| (location, friend.name.clone()))
            }
            _ => None,
        });
        let (location, name) = found.expect("a friend somewhere else");
        if let Some(session) = s.store.session.as_mut() {
            session.user["$locationTag"] = location.clone().into();
        }
        s.features.now.places.search = rune::TextEdit::new(name);
        let marked = items(&s).into_iter().any(|item| {
            matches!(item, Item::Instance { location: at, here: true, .. } if at == location)
        });
        assert!(marked);
    }
}
