//! `FeedLocationLink`, ported from `src/components/feed/FeedLocationLink.tsx`.
//!
//! The feed's location cell is a `Location` with the record's own location, its
//! world name as the hint and its group name as the group hint; the previous
//! instances action is disabled until the world is known and while its history
//! is loading, and the callbacks hand back a payload merged with those three
//! fields.

use crate::state::EntryRow;

/// The `FeedLocationActionPayload` the link hands to its callbacks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionPayload {
    pub location: String,
    pub world_id: String,
    pub world_name: String,
    pub group_name: String,
    /// `selfInvite`, which the link never sets.
    pub self_invite: bool,
}

/// `FeedLocationLink`'s resolved props: the normalised location, the world
/// target, the hints and whether the history action is available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedLink {
    /// `normalizeId(location)`: the location with surrounding space removed.
    pub location: String,
    /// The world the location names, or empty when it names none.
    pub world_target: String,
    pub world_name: String,
    pub group_name: String,
    /// `previousInstancesDisabled`: no world, or the history is loading for this
    /// exact location.
    pub previous_instances_disabled: bool,
}

/// Resolve the link for a record, given the history key the page is loading.
#[must_use]
pub fn resolve(row: &EntryRow, world_name: &str, group_name: &str, loading_history_key: &str) -> FeedLink {
    let location = row.secondary.trim().to_owned();
    let world_target = crate::location::parse_location(&location).world_id;
    FeedLink {
        previous_instances_disabled: world_target.is_empty() || loading_history_key == location,
        location,
        world_target,
        world_name: world_name.to_owned(),
        group_name: group_name.to_owned(),
    }
}

impl FeedLink {
    /// The `Location`'s `location` prop: the normalised location, or the world
    /// when the location is empty.
    #[must_use]
    pub fn display_location(&self) -> &str {
        if self.location.is_empty() {
            &self.world_target
        } else {
            &self.location
        }
    }

    /// The payload a callback receives: the link's own fields win, and the
    /// caller's payload fills whatever the link does not know.
    #[must_use]
    pub fn merge(&self, payload: &ActionPayload) -> ActionPayload {
        ActionPayload {
            location: if self.location.is_empty() {
                payload.location.clone()
            } else {
                self.location.clone()
            },
            world_id: if self.world_target.is_empty() {
                payload.world_id.clone()
            } else {
                self.world_target.clone()
            },
            world_name: if self.world_name.is_empty() {
                payload.world_name.clone()
            } else {
                self.world_name.clone()
            },
            group_name: if self.group_name.is_empty() {
                payload.group_name.clone()
            } else {
                self.group_name.clone()
            },
            self_invite: payload.self_invite,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(location: &str) -> EntryRow {
        EntryRow {
            primary: "Ada".to_owned(),
            secondary: location.to_owned(),
            meta: String::new(),
            kind: "GPS".to_owned(),
        }
    }

    #[test]
    fn the_link_normalises_the_location_and_finds_its_world() {
        let link = resolve(&row("  wrld_1:123~private "), "Beta", "Group", "");
        assert_eq!(link.location, "wrld_1:123~private");
        assert_eq!(link.world_target, "wrld_1");
        assert_eq!(link.world_name, "Beta");
        assert_eq!(link.group_name, "Group");
        assert!(!link.previous_instances_disabled);
        assert_eq!(link.display_location(), "wrld_1:123~private");
    }

    #[test]
    fn the_history_action_is_disabled_without_a_world_or_while_loading() {
        // No world at all.
        let none = resolve(&row(""), "", "", "");
        assert!(none.world_target.is_empty());
        assert!(none.previous_instances_disabled);
        // While the history for this exact location loads.
        let loading = resolve(&row("wrld_1:1"), "", "", "wrld_1:1");
        assert!(loading.previous_instances_disabled);
        // Another location loading its history leaves this one enabled.
        let other = resolve(&row("wrld_1:1"), "", "", "wrld_2:1");
        assert!(!other.previous_instances_disabled);
        // An empty location shows the world instead.
        assert_eq!(none.display_location(), "");
        let world_only = resolve(&row("wrld_1"), "", "", "");
        assert_eq!(world_only.display_location(), "wrld_1");
    }

    #[test]
    fn the_payload_merges_the_links_fields_over_the_callers() {
        let link = resolve(&row("wrld_1:1"), "Beta", "Group", "");
        let payload = ActionPayload {
            location: "other".to_owned(),
            world_id: "other".to_owned(),
            world_name: "Other".to_owned(),
            group_name: "Other".to_owned(),
            self_invite: true,
        };
        let merged = link.merge(&payload);
        assert_eq!(merged.location, "wrld_1:1");
        assert_eq!(merged.world_id, "wrld_1");
        assert_eq!(merged.world_name, "Beta");
        assert_eq!(merged.group_name, "Group");
        // The flag is the caller's, as the link never sets it.
        assert!(merged.self_invite);
        // A bare link keeps whatever the caller knew.
        let bare = resolve(&row(""), "", "", "");
        let merged = bare.merge(&payload);
        assert_eq!(merged.location, "other");
        assert_eq!(merged.world_id, "other");
        assert_eq!(merged.world_name, "Other");
        assert_eq!(merged.group_name, "Other");
    }
}
