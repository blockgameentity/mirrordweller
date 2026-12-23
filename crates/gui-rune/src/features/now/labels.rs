//! What an instance is called: access, region, group, head count and how long.

use crate::accesstype::AccessType;
use crate::location::{parse_location, resolve_region};
use crate::state::State;

/// The access type and instance number, such as "Friends+ · #12345".
pub fn access(location: &str) -> String {
    let parsed = parse_location(location);
    let kind = AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned());
    let number = (!parsed.instance_name.is_empty()).then(|| format!("#{}", parsed.instance_name));
    [Some(kind).filter(|kind| !kind.is_empty()), number]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

pub fn region(location: &str) -> String {
    resolve_region(&parse_location(location)).to_uppercase()
}

pub fn age_gated(location: &str) -> bool {
    parse_location(location).age_gate
}

pub fn group(s: &State, location: &str) -> Option<String> {
    let id = parse_location(location).group_id?;
    let group = s.features.now.info.groups.get(&id)?.as_ref()?;
    (!group.name.is_empty()).then(|| group.name.clone())
}

/// `(people there, capacity)`, each only when known.
pub fn population(s: &State, location: &str) -> (Option<i64>, Option<i64>) {
    let info = &s.features.now.info;
    let instance = info.instances.get(location);
    let world = info.world(&parse_location(location).world_id);
    let capacity = instance
        .and_then(|instance| instance.capacity)
        .or_else(|| world.map(|world| world.capacity))
        .filter(|capacity| *capacity > 0);
    (instance.and_then(|instance| instance.users), capacity)
}

pub fn count_text(users: Option<i64>, capacity: Option<i64>) -> String {
    match (users, capacity) {
        (Some(users), Some(capacity)) => format!("{users}/{capacity}"),
        (Some(users), None) => users.to_string(),
        (None, Some(capacity)) => format!("\u{2014}/{capacity}"),
        (None, None) => String::new(),
    }
}

pub use crate::i18n::duration::text as duration;

/// "Visited 5 min ago", for an instance I left within the last three hours.
pub fn visited(s: &State, location: &str, now_ms: i64) -> Option<String> {
    let at = *s.features.now.info.visited.get(location)?;
    let elapsed = (now_ms - at).max(0);
    if elapsed > 3 * 3_600_000 || super::live::my_location(s) == location {
        return None;
    }
    let (key, count) = if elapsed < 3_600_000 {
        ("side_panel.visited_minutes_ago", (elapsed / 60_000).max(1))
    } else {
        ("side_panel.visited_hours_ago", elapsed / 3_600_000)
    };
    Some(crate::i18n::plural(key, usize::try_from(count).unwrap_or(0)))
}

/// The catalogue's English says "Request Invite"; the rest of this interface is
/// in sentence case. Other languages pass through as translated.
pub fn request_invite(key: &str) -> String {
    let label = crate::i18n::display(key);
    if label == "Request Invite" { "Request invite".to_owned() } else { label }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_durations_read_as_people_say_them() {
        assert_eq!(count_text(Some(3), Some(32)), "3/32");
        assert_eq!(count_text(None, None), "");
        assert_eq!(duration(65 * 60_000), "1h 5m");
        assert_eq!(duration(30_000), "30s");
    }

    #[test]
    fn an_instance_is_named_by_access_and_number() {
        assert!(access("wrld_a:42~region(jp)").contains("#42"));
        assert_eq!(region("wrld_a:42~region(jp)"), "JP");
    }
}
