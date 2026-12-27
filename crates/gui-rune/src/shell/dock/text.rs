//! The words the dock puts under a name: where someone is and for how long.

use crate::i18n;
use crate::location::{ParsedLocation, parse_location};
use crate::shell::slice::Shell;
use crate::state::State;

pub use crate::i18n::duration::text as duration;

fn access_of(parsed: &ParsedLocation) -> String {
    crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned())
}

/// The world's name from the cache the Now page fills; never a raw id.
#[must_use]
pub fn world_name(s: &State, tag: &str) -> String {
    crate::features::now::info::world_name(s, tag, None)
}

fn head_count_of(s: &State, sh: &Shell, tag: &str, parsed: &ParsedLocation) -> Option<String> {
    let found = sh.population.get(tag)?;
    let users = found.users?;
    let capacity = if found.capacity > 0 {
        found.capacity
    } else {
        let world = s.features.now.info.world(&parsed.world_id);
        world.and_then(|w| u64::try_from(w.capacity).ok()).unwrap_or_default()
    };
    Some(if capacity > 0 { format!("{users}/{capacity}") } else { users.to_string() })
}

fn entry_of(sh: &Shell, parsed: &ParsedLocation) -> Vec<String> {
    if parsed.instance_id.is_empty() {
        return Vec::new();
    }
    let mut parts = vec![access_of(parsed)];
    if sh.prefs.show_instance_id && !parsed.instance_name.is_empty() {
        parts.push(format!("#{}", parsed.instance_name));
    }
    parts
}

/// Who may enter and, when wanted, the instance's own name.
#[must_use]
pub fn entry(sh: &Shell, tag: &str) -> Vec<String> {
    let parsed = parse_location(tag);
    entry_of(sh, &parsed)
}

/// A resolved real VRChat world instance split into its world name and
/// secondary instance details (`Friends+ · 12/32`). Its region is drawn as a flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldPlace {
    pub name: String,
    pub region: String,
    pub meta: String,
}

impl WorldPlace {
    /// Joins world name and secondary metadata for plain-text contexts.
    #[must_use]
    pub fn summary(&self) -> String {
        if self.meta.is_empty() {
            self.name.clone()
        } else {
            format!("{} · {}", self.name, self.meta)
        }
    }
}

/// Structured location for a friend row so the UI can style each kind distinctly
/// instead of concatenating status and place into one flat string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceInfo {
    None,
    Private,
    AgeRestricted,
    Traveling(Option<WorldPlace>),
    World(WorldPlace),
}

impl PlaceInfo {
    /// Plain-text description used for accessibility labels.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::Private => i18n::display("location.private"),
            Self::AgeRestricted => i18n::display("dialog.user.info.instance_age_restricted"),
            Self::Traveling(Some(world)) => {
                format!("{} → {}", i18n::display("location.traveling"), world.summary())
            }
            Self::Traveling(None) => i18n::display("location.traveling"),
            Self::World(world) => world.summary(),
        }
    }
}

fn world_place_of(s: &State, sh: &Shell, tag: &str, parsed: &ParsedLocation) -> Option<WorldPlace> {
    if !parsed.is_real_instance {
        return None;
    }
    if parsed.age_gate && !sh.prefs.show_age_gated {
        return None;
    }
    let name = s
        .features
        .now
        .info
        .world(&parsed.world_id)
        .filter(|w| !w.name.is_empty())
        .map_or_else(|| world_name(s, tag), |w| w.name.clone());
    let mut meta_parts = entry_of(sh, parsed);
    meta_parts.extend(head_count_of(s, sh, tag, parsed));
    if sh.population.get(tag).is_some_and(|p| p.closed) {
        meta_parts.push(i18n::display("dialog.user.info.instance_closed"));
    }
    if parsed.strict {
        meta_parts.push(i18n::t("ui.shell.invite_locked", "Invite locked"));
    }
    let region = crate::location::resolve_region(parsed).to_owned();
    Some(WorldPlace { name, region, meta: meta_parts.join(" · ") })
}

/// Splits a real instance tag into its world name and secondary metadata.
/// Returns `None` if `tag` is not a real instance or is hidden by age-gate preferences.
#[must_use]
pub fn world_place(s: &State, sh: &Shell, tag: &str) -> Option<WorldPlace> {
    if !crate::location::is_real_instance(tag) {
        return None;
    }
    let parsed = parse_location(tag);
    world_place_of(s, sh, tag, &parsed)
}

/// Structured place for one friend row. Under an instance heading (`grouped`)
/// only traveling is repeated, because the heading already names the world.
#[must_use]
pub fn place_info(
    s: &State,
    sh: &Shell,
    location: &str,
    destination: &str,
    show_location: bool,
    grouped: bool,
) -> PlaceInfo {
    if location == "traveling" {
        if grouped || !crate::location::is_real_instance(destination) {
            return PlaceInfo::Traveling(None);
        }
        let parsed = parse_location(destination);
        if parsed.age_gate && !sh.prefs.show_age_gated {
            return PlaceInfo::Traveling(None);
        }
        return PlaceInfo::Traveling(world_place_of(s, sh, destination, &parsed));
    }
    if grouped || !show_location {
        return PlaceInfo::None;
    }
    if location == "private" {
        return PlaceInfo::Private;
    }
    if !crate::location::is_real_instance(location) {
        return PlaceInfo::None;
    }
    let parsed = parse_location(location);
    if !parsed.is_real_instance {
        return PlaceInfo::None;
    }
    if parsed.age_gate && !sh.prefs.show_age_gated {
        return PlaceInfo::AgeRestricted;
    }
    world_place_of(s, sh, location, &parsed).map_or(PlaceInfo::None, PlaceInfo::World)
}

/// One line for a location tag: world, access, who is in and whether it closed.
#[must_use]
pub fn place(s: &State, sh: &Shell, tag: &str) -> String {
    if tag == "private" {
        return i18n::display("location.private");
    }
    if !crate::location::is_real_instance(tag) {
        return String::new();
    }
    let parsed = parse_location(tag);
    if !parsed.is_real_instance {
        return String::new();
    }
    if parsed.age_gate && !sh.prefs.show_age_gated {
        return i18n::display("dialog.user.info.instance_age_restricted");
    }
    world_place_of(s, sh, tag, &parsed).map_or_else(String::new, |world| world.summary())
}

/// The region of `tag`, for its flag, unless what the instance is stays hidden.
#[must_use]
pub fn region(s: &State, sh: &Shell, tag: &str) -> String {
    world_place(s, sh, tag).map_or_else(String::new, |world| world.region)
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

    #[test]
    fn place_info_distinguishes_private_world_traveling_and_grouped() {
        let s = State::default();
        let sh = Shell::default();
        let real = "wrld_1234:12345~hidden(usr_abc)~region(eu)";
        assert_eq!(place_info(&s, &sh, "private", "", true, false), PlaceInfo::Private);
        assert_eq!(place_info(&s, &sh, "private", "", true, true), PlaceInfo::None);
        assert_eq!(place_info(&s, &sh, "private", "", false, false), PlaceInfo::None);
        assert_eq!(
            place_info(&s, &sh, "traveling", "", true, false),
            PlaceInfo::Traveling(None)
        );
        match place_info(&s, &sh, real, "", true, false) {
            PlaceInfo::World(world) => {
                assert!(!world.name.is_empty());
                assert_eq!(world.region, "eu");
            }
            other => panic!("expected World, got {other:?}"),
        }
        assert_eq!(place_info(&s, &sh, real, "", true, true), PlaceInfo::None);
    }
}
