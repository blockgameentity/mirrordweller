//! Who goes where on "Friends by place": segments, sorting, favourites,
//! searching and grouping. Pure, so it is tested without a window.

use std::collections::{HashMap, HashSet};

pub use super::sort::{sort, sort_active};
pub use super::worlds::worlds;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Segment {
    #[default]
    Online,
    Favorite,
    SameInstance,
    /// Open instances of my groups, whoever is in them.
    Groups,
    Active,
    Offline,
}

impl Segment {
    pub const ALL: [Self; 6] =
        [Self::Online, Self::Favorite, Self::SameInstance, Self::Groups, Self::Active, Self::Offline];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Favorite => "favorite",
            Self::SameInstance => "same_instance",
            Self::Groups => "groups",
            Self::Active => "active",
            Self::Offline => "offline",
        }
    }
}

/// Which list of the roster a friend is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Bucket {
    #[default]
    Online,
    /// On the website or in the app.
    Active,
    Offline,
}

/// Where a friend can be said to be.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Spot {
    /// A real instance.
    At(String),
    Private,
    Traveling,
    #[default]
    Nowhere,
}

/// One friend, with everything the page sorts and filters by.
#[derive(Debug, Clone, Default)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Pre-lowercased `name` for zero-alloc sorting and searching.
    pub lower_name: String,
    pub username: String,
    pub status: String,
    pub status_text: String,
    pub bucket: Bucket,
    pub spot: Spot,
    /// On the way to `spot` rather than in it.
    pub traveling: bool,
    pub pending_offline: bool,
    /// The game log saw them in my instance.
    pub with_me: bool,
    pub online_since: Option<i64>,
    pub last_login: String,
    pub last_activity: String,
    pub last_seen: String,
    pub since_ms: Option<i64>,
    /// Lowercased world name, group and access type, for searching.
    pub place_words: String,
}

impl Person {
    pub fn place(&self) -> Option<&str> {
        match &self.spot {
            Spot::At(location) => Some(location),
            _ => None,
        }
    }
}

/// The favourites, remote and local.
#[derive(Debug, Clone, Default)]
pub struct Favorites {
    /// `(key, title, friend ids)` in display order.
    pub groups: Vec<(String, String, Vec<String>)>,
    pub all: HashSet<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub sorts: Vec<String>,
    pub selected_groups: Vec<String>,
    pub group_order: Vec<String>,
    pub divide_by_group: bool,
    pub same_instance_in_online: bool,
    pub favorites_in_online: bool,
}

/// The groups the user chose to see, or all of them when the choice is empty.
pub fn selected_keys(favorites: &Favorites, configured: &[String]) -> HashSet<String> {
    let known = |key: &String| favorites.groups.iter().any(|group| &group.0 == key);
    let chosen: HashSet<String> = configured.iter().filter(|key| known(key)).cloned().collect();
    if chosen.is_empty() {
        favorites.groups.iter().map(|group| group.0.clone()).collect()
    } else {
        chosen
    }
}

fn selected_ids(favorites: &Favorites, keys: &HashSet<String>) -> HashSet<String> {
    if favorites.groups.is_empty() {
        return favorites.all.clone();
    }
    favorites
        .groups
        .iter()
        .filter(|group| keys.contains(&group.0))
        .flat_map(|group| group.2.iter().cloned())
        .collect()
}

pub(crate) fn matches_lower(person: &Person, query: &str, favorite: bool) -> bool {
    if query.is_empty() {
        return true;
    }
    let name_hit = if !person.lower_name.is_empty() {
        person.lower_name.contains(query)
    } else {
        person.name.to_lowercase().contains(query)
    };
    name_hit
        || [&person.username, &person.status_text]
            .iter()
            .any(|value| !value.is_empty() && value.to_lowercase().contains(query))
        || person.place().is_some_and(|place| place.to_lowercase().contains(query))
        || person.place_words.contains(query)
        || (query == "favorite" && favorite)
}

/// The instances friends share: mine with one friend, others with two.
pub fn shared<'a>(candidates: &[&'a Person], mine: &str) -> Vec<(String, Vec<&'a Person>)> {
    let mut groups: Vec<(String, Vec<&Person>)> = Vec::new();
    let mut by_loc: HashMap<&str, usize> = HashMap::new();
    for person in candidates {
        let location = if person.with_me && !mine.is_empty() {
            mine
        } else if person.bucket == Bucket::Online {
            match person.place() {
                Some(place) => place,
                None => continue,
            }
        } else {
            continue;
        };
        if let Some(&idx) = by_loc.get(location) {
            groups[idx].1.push(person);
        } else {
            by_loc.insert(location, groups.len());
            groups.push((location.to_owned(), vec![person]));
        }
    }
    groups.retain(|(location, friends)| friends.len() >= if location == mine { 1 } else { 2 });
    groups.sort_by_key(|group| std::cmp::Reverse(group.1.len()));
    groups
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    All,
    Together,
    FavoriteFriends,
    Favorites,
    Group(String),
    Others,
    Private,
    Website,
    Offline,
}

#[derive(Debug, Clone)]
pub struct Section<'a> {
    pub key: String,
    pub title: Title,
    pub collapsible: bool,
    pub people: Vec<&'a Person>,
}

fn section<'a>(key: &str, title: Title, people: Vec<&'a Person>) -> Section<'a> {
    Section { key: key.to_owned(), title, collapsible: false, people }
}

/// Every list the segments are cut from.
pub struct Lists<'a> {
    pub online: Vec<&'a Person>,
    pub active: Vec<&'a Person>,
    pub offline: Vec<&'a Person>,
    pub favorite: Vec<&'a Person>,
    pub same: Vec<(String, Vec<&'a Person>)>,
    same_ids: HashSet<&'a str>,
    /// Favourites the online segment keeps apart (or hides).
    exclude: HashSet<String>,
}

impl<'a> Lists<'a> {
    pub fn new(people: &'a [Person], favorites: &Favorites, options: &Options, mine: &str) -> Self {
        let of = |bucket: Bucket| -> Vec<&'a Person> {
            people.iter().filter(|person| person.bucket == bucket).collect()
        };
        let mut online = of(Bucket::Online);
        let mut active = of(Bucket::Active);
        let mut offline = of(Bucket::Offline);
        sort(&mut online, &options.sorts);
        sort_active(&mut active, &options.sorts);
        sort(&mut offline, &options.sorts);
        let keys = selected_keys(favorites, &options.selected_groups);
        let selected = selected_ids(favorites, &keys);
        let favorite =
            online.iter().copied().filter(|person| selected.contains(&person.id)).collect();
        let mut candidates = online.clone();
        candidates.extend(
            people.iter().filter(|person| person.with_me && person.bucket != Bucket::Online),
        );
        sort(&mut candidates, &options.sorts);
        let same = shared(&candidates, mine);
        let same_ids =
            same.iter().flat_map(|group| group.1.iter().map(|person| person.id.as_str())).collect();
        let exclude =
            if options.selected_groups.is_empty() { favorites.all.clone() } else { selected };
        Self { online, active, offline, favorite, same, same_ids, exclude }
    }

    fn apart(&self, list: &[&'a Person]) -> Vec<&'a Person> {
        list.iter().copied().filter(|person| !self.same_ids.contains(person.id.as_str())).collect()
    }

    fn count_apart(&self, list: &[&'a Person]) -> usize {
        list.iter().filter(|person| !self.same_ids.contains(person.id.as_str())).count()
    }

    fn online_segment(&self, options: &Options) -> Vec<&'a Person> {
        self.online
            .iter()
            .copied()
            .filter(|person| options.favorites_in_online || !self.exclude.contains(&person.id))
            .collect()
    }

    fn same_people(&self) -> Vec<&'a Person> {
        self.same.iter().flat_map(|group| group.1.iter().copied()).collect()
    }

    pub fn count(&self, segment: Segment, options: &Options) -> usize {
        match segment {
            Segment::Online => {
                let same: usize = self.same.iter().map(|group| group.1.len()).sum();
                let apart_online = self
                    .online
                    .iter()
                    .filter(|person| {
                        (options.favorites_in_online || !self.exclude.contains(&person.id))
                            && !self.same_ids.contains(person.id.as_str())
                    })
                    .count();
                apart_online + if options.same_instance_in_online { same } else { 0 }
            }
            Segment::Favorite => self.favorite.len(),
            Segment::SameInstance => self.same.iter().map(|group| group.1.len()).sum(),
            // These are places, not people.
            Segment::Groups => 0,
            Segment::Active => self.count_apart(&self.active),
            Segment::Offline => self.count_apart(&self.offline),
        }
    }

    pub fn sections(
        &self,
        segment: Segment,
        query: &str,
        favorites: &Favorites,
        options: &Options,
    ) -> Vec<Section<'a>> {
        let query_lower = query.trim().to_lowercase();
        let mut sections = if query_lower.is_empty() {
            self.segment_sections(segment, favorites, options)
        } else {
            let mut seen = HashSet::new();
            let found = [&self.favorite, &self.online, &self.active, &self.offline]
                .into_iter()
                .flatten()
                .copied()
                .filter(|person| seen.insert(person.id.as_str()))
                .filter(|person| {
                    matches_lower(person, &query_lower, favorites.all.contains(&person.id))
                })
                .collect();
            vec![section("flat", Title::All, found)]
        };
        sections.retain(|section| !section.people.is_empty());
        sections
    }

    fn segment_sections(
        &self,
        segment: Segment,
        favorites: &Favorites,
        options: &Options,
    ) -> Vec<Section<'a>> {
        match segment {
            Segment::Favorite if options.divide_by_group => {
                by_group(&self.favorite, "favorite", Title::Favorites, favorites, options)
            }
            Segment::Favorite => vec![section("favorite", Title::Favorites, self.favorite.clone())],
            Segment::SameInstance => {
                vec![section("same", Title::Together, self.same_people())]
            }
            Segment::Groups => Vec::new(),
            Segment::Active => vec![section("active", Title::Website, self.apart(&self.active))],
            Segment::Offline => {
                vec![section("offline", Title::Offline, self.apart(&self.offline))]
            }
            Segment::Online => self.online_sections(favorites, options),
        }
    }

    fn online_sections(&self, favorites: &Favorites, options: &Options) -> Vec<Section<'a>> {
        let mut sections = Vec::new();
        let base = self.online_segment(options);
        let remaining = if options.same_instance_in_online {
            sections.push(section("same", Title::Together, self.same_people()));
            self.apart(&base)
        } else {
            base
        };
        let (liked, others): (Vec<&Person>, Vec<&Person>) =
            remaining.into_iter().partition(|person| self.exclude.contains(&person.id));
        if options.divide_by_group {
            sections.extend(by_group(
                &liked,
                "online:favorite",
                Title::FavoriteFriends,
                favorites,
                options,
            ));
        } else {
            sections.push(section("online:favorites", Title::FavoriteFriends, liked));
        }
        let (hidden, visible): (Vec<&Person>, Vec<&Person>) =
            others.into_iter().partition(|person| person.spot == Spot::Private && !person.with_me);
        sections.push(section("online:remaining", Title::Others, visible));
        for (key, title, people) in [
            ("private-location", Title::Private, hidden),
            ("website", Title::Website, self.apart(&self.active)),
        ] {
            sections.push(Section { collapsible: true, ..section(key, title, people) });
        }
        sections
    }
}

fn by_group<'a>(
    people: &[&'a Person],
    prefix: &str,
    ungrouped: Title,
    favorites: &Favorites,
    options: &Options,
) -> Vec<Section<'a>> {
    let by_id: HashMap<&str, &Person> =
        people.iter().map(|person| (person.id.as_str(), *person)).collect();
    let keys = selected_keys(favorites, &options.selected_groups);
    let rank = |key: &str| options.group_order.iter().position(|it| it == key);
    let mut groups: Vec<_> =
        favorites.groups.iter().filter(|group| keys.contains(&group.0)).collect();
    // Account groups come before the ones kept on this machine.
    groups.sort_by_key(|group| {
        let at = rank(&group.0).unwrap_or(usize::MAX);
        (group.0.starts_with("local:"), at, group.1.to_lowercase())
    });
    let mut seen = HashSet::new();
    let mut sections = Vec::new();
    for (key, label, ids) in groups {
        let mut members: Vec<&Person> =
            ids.iter().filter_map(|id| by_id.get(id.as_str()).copied()).collect();
        seen.extend(members.iter().map(|person| person.id.as_str()));
        sort(&mut members, &options.sorts);
        sections.push(Section {
            collapsible: true,
            ..section(&format!("{prefix}:{key}"), Title::Group(label.clone()), members)
        });
    }
    let rest = people.iter().copied().filter(|p| !seen.contains(p.id.as_str())).collect();
    sections.push(Section {
        collapsible: true,
        ..section(&format!("{prefix}:ungrouped"), ungrouped, rest)
    });
    sections
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
