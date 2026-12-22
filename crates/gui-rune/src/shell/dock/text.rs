//! The words the dock puts under a name: where someone is and for how long.

use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::Shell;

/// `timeToText`: the two largest units, seconds only under a minute.
#[must_use]
pub fn duration(ms: i64) -> String {
    let total = ms.max(0) / 1000;
    let (days, hours) = (total / 86_400, total % 86_400 / 3600);
    let (minutes, seconds) = (total % 3600 / 60, total % 60);
    if total < 60 {
        format!("{seconds}s")
    } else if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

fn access(tag: &str) -> String {
    let parsed = parse_location(tag);
    crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned())
}

/// The world's name, while it is still being looked up an ellipsis.
#[must_use]
pub fn world_name(sh: &Shell, tag: &str) -> String {
    let id = parse_location(tag).world_id;
    sh.worlds.get(&id).map(|w| w.name.as_str()).filter(|n| !n.is_empty()).map_or_else(
        || "…".to_owned(),
        str::to_owned,
    )
}

/// `12/32`, when the instance has been counted.
#[must_use]
pub fn head_count(sh: &Shell, tag: &str) -> Option<String> {
    let found = sh.population.get(tag)?;
    let users = found.users?;
    let capacity = if found.capacity > 0 {
        found.capacity
    } else {
        sh.worlds.get(&parse_location(tag).world_id).map_or(0, |w| w.capacity)
    };
    Some(if capacity > 0 { format!("{users}/{capacity}") } else { users.to_string() })
}

/// One line for a location tag: world, access, who is in and whether it closed.
#[must_use]
pub fn place(sh: &Shell, tag: &str) -> String {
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
    let mut parts = vec![world_name(sh, tag)];
    if !parsed.instance_id.is_empty() {
        parts.push(access(tag));
        if !parsed.region.is_empty() {
            parts.push(parsed.region.to_uppercase());
        }
        if sh.prefs.show_instance_id && !parsed.instance_name.is_empty() {
            parts.push(format!("#{}", parsed.instance_name));
        }
    }
    parts.extend(head_count(sh, tag));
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
pub fn traveling(sh: &Shell, destination: &str) -> String {
    let base = i18n::display("location.traveling");
    if crate::location::is_real_instance(destination) {
        format!("{base} → {}", place(sh, destination))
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
