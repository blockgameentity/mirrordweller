//! The favourite groups on "Friends by place": which are chosen, and people sorted into them.

use std::collections::{HashMap, HashSet};

use super::model::{Options, Person, Section, Title, section, sort};

/// The favourites, remote and local.
#[derive(Debug, Clone, Default)]
pub struct Favorites {
    /// `(key, title, friend ids)` in display order.
    pub groups: Vec<(String, String, Vec<String>)>,
    pub all: HashSet<String>,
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

pub(super) fn selected_ids(favorites: &Favorites, keys: &HashSet<String>) -> HashSet<String> {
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

pub(super) fn by_group<'a>(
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
