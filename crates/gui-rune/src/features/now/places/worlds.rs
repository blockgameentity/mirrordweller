//! The worlds view: friends by world, then by instance.

use super::model::Person;
use crate::location::parse_location;

/// One instance of a world, in the worlds view.
#[derive(Debug, Clone)]
pub struct WorldInstance<'a> {
    pub location: String,
    pub current: bool,
    pub people: Vec<&'a Person>,
}

#[derive(Debug, Clone)]
pub struct WorldGroup<'a> {
    pub world_id: String,
    pub count: usize,
    pub instances: Vec<WorldInstance<'a>>,
}

/// Friends by world: mine first, then the most friends, instances and by name.
pub fn worlds<'a>(
    people: &[&'a Person],
    mine: &str,
    name: impl Fn(&str) -> String,
) -> Vec<WorldGroup<'a>> {
    let mut groups: Vec<WorldGroup> = Vec::new();
    for person in people {
        let location = if person.with_me && !mine.is_empty() {
            mine
        } else {
            match person.place() {
                Some(place) => place,
                None => continue,
            }
        };
        let world_id = parse_location(location).world_id;
        let at = match groups.iter().position(|group| group.world_id == world_id) {
            Some(at) => at,
            None => {
                groups.push(WorldGroup { world_id, count: 0, instances: Vec::new() });
                groups.len() - 1
            }
        };
        let group = &mut groups[at];
        group.count += 1;
        match group.instances.iter_mut().find(|instance| instance.location == location) {
            Some(instance) => instance.people.push(person),
            None => group.instances.push(WorldInstance {
                location: location.to_owned(),
                current: location == mine,
                people: vec![person],
            }),
        }
    }
    for group in &mut groups {
        group.instances.sort_by(|a, b| {
            b.current
                .cmp(&a.current)
                .then(b.people.len().cmp(&a.people.len()))
                .then_with(|| a.location.cmp(&b.location))
        });
    }
    let current = |group: &WorldGroup| group.instances.first().is_some_and(|it| it.current);
    groups.sort_by_cached_key(|group| {
        (
            !current(group),
            std::cmp::Reverse((group.count, group.instances.len())),
            name(&group.world_id).to_lowercase(),
        )
    });
    groups
}

