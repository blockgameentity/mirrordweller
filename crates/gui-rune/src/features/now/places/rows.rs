//! The list: what its rows are, in order. They share one height so that a long
//! list only builds what is on screen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::model::{self, Bucket, Lists, Person, Section, Segment, Spot, Title};
use super::State;
use crate::features::now::info::world_name;
use crate::i18n;
use crate::shell::GroupRoom;
use crate::state::State as App;
use crate::ui::flow::across;

/// The narrowest a place and a person may get before there are fewer to a line.
const PLACE: f32 = 420.0;
const ULTRAWIDE_PLACE: f32 = 460.0;
const PERSON: f32 = 220.0;

/// How many places and people stand side by side.
#[derive(Debug, Clone, Copy)]
struct Across {
    places: usize,
    people: usize,
}

impl Across {
    fn of(s: &App) -> Self {
        let width = super::view::width(s) - 16.0;
        let place_min = if crate::shell::is_ultrawide(s) { ULTRAWIDE_PLACE } else { PLACE };
        Self {
            places: across(width, place_min).min(5),
            people: across(width, PERSON).min(8),
        }
    }
}

/// An instance and the friends in it.
#[derive(Debug, Clone)]
pub struct Place {
    pub key: String,
    pub location: String,
    pub friends: Vec<Entry>,
    pub here: bool,
    pub in_world: bool,
    /// Set for a group's open instance that no friend is in.
    pub room: Option<Rc<GroupRoom>>,
}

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
    /// Instances side by side. `across` is how many fit, so that a short line keeps its columns.
    Places { key: String, places: Vec<Place>, across: usize },
    People { key: String, friends: Vec<Entry>, across: usize },
}

impl Item {
    pub fn key(&self) -> &str {
        match self {
            Self::Heading { key, .. }
            | Self::Places { key, .. }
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

/// `said`: the heading above already tells where they are.
fn entry(person: &Person, favorite: bool, said: bool) -> Entry {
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
    let place = if said && !person.status_text.is_empty() { String::new() } else { place };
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

/// A place before it is dealt into lines: where, who is there and whether I am.
type Spotted = (String, Vec<Entry>, bool);

/// Instances side by side.
fn places(out: &mut Vec<Item>, prefix: &str, found: Vec<Spotted>, in_world: bool, across: usize) {
    let row_across = across.min(found.len()).max(1);
    let mut found = found.into_iter().peekable();
    while found.peek().is_some() {
        let line: Vec<Place> = found
            .by_ref()
            .take(row_across)
            .map(|(location, friends, here)| Place {
                key: format!("{prefix}:{location}"),
                location,
                friends,
                here,
                in_world,
                room: None,
            })
            .collect();
        let key = line.first().map(|place| place.key.clone()).unwrap_or_default();
        out.push(Item::Places { key, places: line, across: row_across });
    }
}

fn people(out: &mut Vec<Item>, prefix: &str, friends: Vec<Entry>, across: usize) {
    for chunk in friends.chunks(across) {
        out.push(Item::People {
            key: format!("{prefix}:{}", chunk.first().map_or("", |friend| friend.id.as_str())),
            friends: chunk.to_vec(),
            across,
        });
    }
}

struct Build<'a> {
    state: &'a State,
    favorites: &'a model::Favorites,
    mine: String,
    /// My instance, which offers no Join wherever it is listed.
    here: String,
    across: Across,
}

impl Build<'_> {
    fn entry(&self, person: &Person) -> Entry {
        entry(person, self.favorites.all.contains(&person.id), false)
    }

    /// Under a heading that says where they are.
    fn entry_below(&self, person: &Person, by_place: bool) -> Entry {
        entry(person, self.favorites.all.contains(&person.id), !by_place && !person.pending_offline && !person.traveling)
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
        let mut found: Vec<(String, Vec<Entry>)> = Vec::new();
        let mut by_loc: HashMap<String, usize> = HashMap::new();
        let mut others = Vec::new();
        for person in section.people.iter().filter(|person| !at_top(person)) {
            match location_of(person) {
                Some(location) => {
                    if let Some(&idx) = by_loc.get(&location) {
                        found[idx].1.push(self.entry(person));
                    } else {
                        let idx = found.len();
                        by_loc.insert(location.clone(), idx);
                        found.push((location, vec![self.entry(person)]));
                    }
                }
                None => others.push(self.entry_below(person, by_place)),
            }
        }
        let found = found
            .into_iter()
            .map(|(location, friends)| {
                let here = location == self.here;
                (location, friends, here)
            })
            .collect();
        places(out, &section.key, found, false, self.across.places);
        people(out, &section.key, others, self.across.people);
    }
}

#[derive(Clone)]
struct Built {
    version: u64,
    items: Rc<Vec<Item>>,
    counts: [usize; 6],
}

#[derive(PartialEq, Eq)]
struct CacheKey {
    sh_rev: u64,
    roster_rev: u64,
    roster_len: usize,
    favorites_fp: u64,
    live_fp: u64,
    arrivals_rev: u64,
    arrivals_len: usize,
    session_fp: u64,
    info_rev: u64,
    info_lens: (usize, usize),
    prefs_fp: u64,
    collapsed_fp: u64,
    segment: Segment,
    across: (usize, usize),
    lang: &'static str,
    search: String,
}

thread_local! {
    static PLACES_CACHE: RefCell<(u64, Option<(CacheKey, Built)>)> = const { RefCell::new((0, None)) };
}

fn fingerprint_key(s: &App, across: Across) -> CacheKey {
    let sh_rev = crate::shell::rev(s);
    let roster_rev = s.store.roster.revision;
    let roster_len = s.store.roster.friends.len();

    let fav = &s.store.favorites;
    let favorites_fp = {
        let mut h = DefaultHasher::new();
        fav.run_id.hash(&mut h);
        fav.revision.hash(&mut h);
        fav.friend_ids.len().hash(&mut h);
        fav.friend_groups.len().hash(&mut h);
        fav.friends_by_group.len().hash(&mut h);
        fav.local_friends.len().hash(&mut h);
        h.finish()
    };

    let now = &s.features.now;
    let live_fp = {
        let mut h = DefaultHasher::new();
        now.live.revision.hash(&mut h);
        now.live.game_running.hash(&mut h);
        now.live.location.hash(&mut h);
        now.live.destination.hash(&mut h);
        now.live.world_name.hash(&mut h);
        now.live.log_location.hash(&mut h);
        now.live.observed.len().hash(&mut h);
        now.live.presence.len().hash(&mut h);
        now.live.times.len().hash(&mut h);
        h.finish()
    };

    let session_fp = {
        let mut h = DefaultHasher::new();
        if let Some(session) = &s.store.session {
            session.user_id.hash(&mut h);
            session.user.get("$locationTag").and_then(serde_json::Value::as_str).hash(&mut h);
            session.user.get("location").and_then(serde_json::Value::as_str).hash(&mut h);
            session.user.get("travelingToLocation").and_then(serde_json::Value::as_str).hash(&mut h);
        }
        h.finish()
    };

    let prefs_fp = {
        let mut h = DefaultHasher::new();
        now.prefs.worlds_view.hash(&mut h);
        now.prefs.same_instance_in_online.hash(&mut h);
        now.prefs.favorites_in_online.hash(&mut h);
        now.prefs.divide_by_group.hash(&mut h);
        now.prefs.sidebar_groups.hash(&mut h);
        now.prefs.group_order.hash(&mut h);
        now.prefs.sorts.hash(&mut h);
        h.finish()
    };

    let mut collapsed_fp = (now.places.collapsed.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for key in &now.places.collapsed {
        let mut ch = DefaultHasher::new();
        key.hash(&mut ch);
        collapsed_fp ^= ch.finish();
    }

    CacheKey {
        sh_rev,
        roster_rev,
        roster_len,
        favorites_fp,
        live_fp,
        arrivals_rev: now.arrivals.revision,
        arrivals_len: now.arrivals.known.len(),
        session_fp,
        info_rev: now.info.revision,
        info_lens: (now.info.worlds.len(), now.info.last_seen.len()),
        prefs_fp,
        collapsed_fp,
        segment: now.places.segment,
        across: (across.places, across.people),
        lang: i18n::language(),
        search: now.places.search.text.clone(),
    }
}

fn build_all(s: &App, across: Across, version: u64) -> Built {
    let now = &s.features.now;
    let state = &now.places;
    let everyone = super::people(s);
    let favorites = super::favorites(s);
    let options = super::options(s);
    let here = super::here(s);
    let mine = super::mine(s);
    let lists = Lists::new(&everyone, &favorites, &options, &mine);
    let counts = Segment::ALL.map(|segment| match segment {
        Segment::Groups => crate::shell::group_rooms(s).len(),
        segment => lists.count(segment, &options),
    });
    let query = state.search.text.as_str();
    let build = Build { state, favorites: &favorites, mine, here: here.clone(), across };
    let mut out = Vec::new();

    let searching = !query.trim().is_empty();
    let top = !searching
        && !here.is_empty()
        && (now.prefs.worlds_view || state.segment == Segment::Online);
    if top && !now.prefs.worlds_view {
        let friends = everyone
            .iter()
            .filter(|person| {
                (person.with_me && !build.mine.is_empty())
                    || (person.bucket == Bucket::Online && person.place() == Some(here.as_str()))
            })
            .map(|person| build.entry(person))
            .collect();
        places(&mut out, "here", vec![(here.clone(), friends, true)], false, build.across.places);
    }

    if now.prefs.worlds_view {
        let query_lower = query.trim().to_lowercase();
        let online: Vec<&Person> = lists
            .online
            .iter()
            .copied()
            .filter(|person| {
                model::matches_lower(person, &query_lower, favorites.all.contains(&person.id))
            })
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
            let found = group
                .instances
                .into_iter()
                .map(|it| {
                    let friends = it.people.iter().map(|person| build.entry(person)).collect();
                    let at_home = it.current || it.location == here;
                    (it.location, friends, at_home)
                })
                .collect();
            places(&mut out, "world", found, true, build.across.places);
        }
        let hidden: Vec<Entry> = online
            .iter()
            .filter(|person| person.spot == Spot::Private && !person.with_me)
            .map(|person| build.entry_below(person, false))
            .collect();
        if !hidden.is_empty() {
            out.push(Item::Heading {
                key: "worlds-private".to_owned(),
                title: heading(&Title::Private),
                count: hidden.len(),
                collapse: None,
            });
            people(&mut out, "worlds-private", hidden, build.across.people);
        }
        super::group_rooms::add(s, &mut out, query, build.across.places);
        return Built { version, items: Rc::new(out), counts };
    }

    let plain_segment = matches!(state.segment, Segment::Active | Segment::Offline);
    for section in lists.sections(state.segment, query, &favorites, &options) {
        build.section(&mut out, &section, plain_segment && !searching, top);
    }
    if searching || matches!(state.segment, Segment::Online | Segment::Groups) {
        super::group_rooms::add(s, &mut out, query, build.across.places);
    }
    Built { version, items: Rc::new(out), counts }
}

fn cached(s: &App) -> Built {
    let across = Across::of(s);
    let key = fingerprint_key(s, across);
    PLACES_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some((prev_key, built)) = guard.1.as_ref() {
            if *prev_key == key {
                return built.clone();
            }
        }
        guard.0 = guard.0.wrapping_add(1);
        let version = guard.0;
        let built = build_all(s, across, version);
        guard.1 = Some((key, built.clone()));
        built
    })
}

/// Everything the list shows plus segment counts and cache version in a single lookup.
pub fn cached_view(s: &App) -> (Rc<Vec<Item>>, [usize; 6], u64) {
    let built = cached(s);
    (built.items, built.counts, built.version)
}

/// Everything the list shows, in order.
#[cfg(test)]
pub fn items(s: &App) -> Vec<Item> {
    (*cached(s).items).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(count: usize) -> Vec<Entry> {
        (0..count).map(|at| Entry { id: format!("usr_{at}"), ..Entry::default() }).collect()
    }

    #[test]
    fn instances_are_dealt_into_lines_and_nobody_is_lost() {
        let mut out = Vec::new();
        let found = vec![("wrld_x:1".into(), entries(9), false), ("wrld_y:1".into(), entries(2), false)];
        places(&mut out, "a", found, false, 2);
        let shown: usize = out
            .iter()
            .map(|item| match item {
                Item::Places { places, .. } => places.iter().map(|it| it.friends.len()).sum(),
                _ => 0,
            })
            .sum();
        assert_eq!((out.len(), shown), (1, 11));
    }

    #[test]
    fn my_instance_is_still_marked_when_the_list_is_filtered() {
        let mut s = App::default();
        crate::demo::fill(&mut s);
        s.features.now.live.game_running = false;
        let found = items(&s).into_iter().find_map(|item| match item {
            Item::Places { places, .. } => places
                .into_iter()
                .find(|place| !place.here)
                .and_then(|it| it.friends.first().map(|f| (it.location.clone(), f.name.clone()))),
            _ => None,
        });
        let (location, name) = found.expect("a friend somewhere else");
        if let Some(session) = s.store.session.as_mut() {
            session.user["$locationTag"] = location.clone().into();
        }
        s.features.now.places.search = rune::TextEdit::new(name);
        let marked = items(&s).into_iter().any(|item| {
            matches!(item, Item::Places { places, .. } if places.iter().any(|it| it.here && it.location == location))
        });
        assert!(marked);
    }
}
