//! The words the dock puts under a name: where someone is and for how long.

use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::Shell;
use crate::state::State;

pub use crate::i18n::duration::text as duration;

fn access(tag: &str) -> String {
    let parsed = parse_location(tag);
    crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned())
}

/// The world's name from the cache the Now page fills; never a raw id.
#[must_use]
pub fn world_name(s: &State, tag: &str) -> String {
    crate::features::now::info::world_name(s, tag, None)
}

/// `12/32`, when the instance has been counted.
#[must_use]
pub fn head_count(s: &State, sh: &Shell, tag: &str) -> Option<String> {
    let found = sh.population.get(tag)?;
    let users = found.users?;
    let capacity = if found.capacity > 0 {
        found.capacity
    } else {
        let world = s.features.now.info.world(&parse_location(tag).world_id);
        world.and_then(|w| u64::try_from(w.capacity).ok()).unwrap_or_default()
    };
    Some(if capacity > 0 { format!("{users}/{capacity}") } else { users.to_string() })
}

/// Who may enter, the region and, when wanted, the instance's own name.
#[must_use]
pub fn entry(sh: &Shell, tag: &str) -> Vec<String> {
    let parsed = parse_location(tag);
    if parsed.instance_id.is_empty() {
        return Vec::new();
    }
    let mut parts = vec![access(tag)];
    if !parsed.region.is_empty() {
        parts.push(parsed.region.to_uppercase());
    }
    if sh.prefs.show_instance_id && !parsed.instance_name.is_empty() {
        parts.push(format!("#{}", parsed.instance_name));
    }
    parts
}

/// One line for a location tag: world, access, who is in and whether it closed.
#[must_use]
pub fn place(s: &State, sh: &Shell, tag: &str) -> String {
    if tag == "private" {
        return i18n::display("location.private");
    }
    let parsed = parse_location(tag);
    if !parsed.is_real_instance {
        return String::new();
    }
    if parsed.age_gate && !sh.prefs.show_age_gated {
        return i18n::display("dialog.user.info.instance_age_restricted");
    }
    let mut parts = vec![world_name(s, tag)];
    parts.extend(entry(sh, tag));
    parts.extend(head_count(s, sh, tag));
    if sh.population.get(tag).is_some_and(|p| p.closed) {
        parts.push(i18n::display("dialog.user.info.instance_closed"));
    }
    if parsed.strict {
        parts.push(i18n::t("ui.shell.invite_locked", "Invite locked"));
    }
    parts.join(" · ")
}

/// The line for someone travelling to `destination`.
#[must_use]
pub fn traveling(s: &State, sh: &Shell, destination: &str) -> String {
    let base = i18n::display("location.traveling");
    if crate::location::is_real_instance(destination) {
        format!("{base} → {}", place(s, sh, destination))
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stay_is_told_in_its_two_largest_units() {
        for (ms, expected) in [(5_000, "5s"), (125_000, "2m"), (3_720_000, "1h 2m")] {
            assert_eq!(duration(ms), expected);
        }
    }
}
