//! The group-instance cards in the sidebar's nav, ported from
//! `src/components/layout/AppNavGroupInstanceCards.tsx`.
//!
//! The rules are what the component gates on, kept pure so they can be tested:
//! an instance is listed only when it is open, when an age-gated one is allowed
//! and when it is not hidden for having nobody in it, and the list stops at
//! `MAX_VISIBLE_INSTANCES`.

/// `MAX_VISIBLE_INSTANCES`.
pub const MAX_VISIBLE_INSTANCES: usize = 8;

/// The fields the rules read from a group instance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupInstance {
    pub group_id: String,
    pub group_name: String,
    /// The world's name, which the card's tooltip and title show.
    pub world_name: String,
    /// The instance tag, which carries `~ageGate` for an age-gated instance.
    pub location: String,
    pub open: bool,
    /// The instance's occupancy; `None` is the source's `userCount === null`.
    pub user_count: Option<i64>,
    pub age_gate: bool,
}

impl GroupInstance {
    /// `isAgeGatedInstance`: the flag, or the tag carrying `~ageGate`.
    #[must_use]
    pub fn is_age_gated(&self) -> bool {
        self.age_gate || self.location.contains("~ageGate")
    }

    /// `resolveGroupName`: the instance's own name, else the group's, else the
    /// id — the chain the source falls back through.
    #[must_use]
    pub fn group_label(&self) -> &str {
        if !self.group_name.is_empty() {
            &self.group_name
        } else if !self.world_name.is_empty() {
            &self.world_name
        } else {
            &self.group_id
        }
    }

    /// The card's title: the world's name, or the instance tag when the record
    /// has no world name.
    #[must_use]
    pub fn world_label(&self) -> &str {
        if self.world_name.is_empty() {
            &self.location
        } else {
            &self.world_name
        }
    }

    /// The second line: the count when the record reports one, else the group's
    /// name. A count of zero is a count, not a fallback.
    #[must_use]
    pub fn subtitle(&self) -> String {
        self.user_count.map_or_else(
            || self.group_label().to_owned(),
            |count| crate::i18n::plural("side_panel.group_instances_count", count.max(0) as usize),
        )
    }

    /// Whether the card is listed at all, given the two preferences.
    #[must_use]
    pub fn is_listed(&self, hide_empty: bool, show_age_gated: bool) -> bool {
        if !self.open {
            return false;
        }
        if !show_age_gated && self.is_age_gated() {
            return false;
        }
        if hide_empty {
            if let Some(count) = self.user_count {
                if count <= 0 {
                    return false;
                }
            }
        }
        true
    }
}

/// `AppNavGroupInstanceCards`'s visibility: nothing at all when the preference
/// is off or the nav is collapsed, otherwise the listed instances capped.
#[must_use]
pub fn visible_instances(
    instances: &[GroupInstance],
    show_group_instances: bool,
    collapsed: bool,
    hide_empty: bool,
    show_age_gated: bool,
) -> Vec<&GroupInstance> {
    if !show_group_instances || collapsed {
        return Vec::new();
    }
    instances
        .iter()
        .filter(|instance| instance.is_listed(hide_empty, show_age_gated))
        .take(MAX_VISIBLE_INSTANCES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(open: bool, user_count: Option<i64>, location: &str) -> GroupInstance {
        GroupInstance {
            group_id: "grp_1".to_owned(),
            group_name: "Group".to_owned(),
            world_name: "World".to_owned(),
            location: location.to_owned(),
            open,
            user_count,
            age_gate: false,
        }
    }

    #[test]
    fn a_closed_instance_is_never_listed() {
        let closed = instance(false, Some(3), "wrld_1:8");
        assert!(!closed.is_listed(false, true));
        assert!(!closed.is_listed(true, true));
    }

    #[test]
    fn an_age_gated_instance_needs_the_preference_and_the_flag_or_the_tag() {
        let flagged = GroupInstance {
            age_gate: true,
            ..instance(true, Some(3), "wrld_1:8")
        };
        assert!(!flagged.is_listed(false, false));
        assert!(flagged.is_listed(false, true));
        let tagged = instance(true, Some(3), "wrld_1:8~ageGate");
        assert!(tagged.is_age_gated());
        assert!(!tagged.is_listed(false, false));
        assert!(!instance(true, Some(3), "wrld_1:8").is_age_gated());
    }

    #[test]
    fn hiding_empty_drops_zero_and_missing_counts_but_keeps_a_real_one() {
        assert!(!instance(true, Some(0), "wrld_1:8").is_listed(true, true));
        assert!(!instance(true, None, "wrld_1:8").is_listed(true, true));
        assert!(instance(true, Some(1), "wrld_1:8").is_listed(true, true));
        // Without the preference an empty open instance still shows.
        assert!(instance(true, Some(0), "wrld_1:8").is_listed(false, true));
    }

    #[test]
    fn the_list_is_empty_when_the_preference_is_off_or_the_nav_is_collapsed_and_capped_at_eight() {
        let many: Vec<GroupInstance> = (0..12)
            .map(|_| instance(true, Some(2), "wrld_1:8"))
            .collect();
        assert!(visible_instances(&many, false, false, false, true).is_empty());
        assert!(visible_instances(&many, true, true, false, true).is_empty());
        assert_eq!(visible_instances(&many, true, false, false, true).len(), 8);
        assert!(visible_instances(&[], true, false, false, true).is_empty());
    }

    #[test]
    fn the_subtitle_prefers_a_count_including_zero() {
        let counted = instance(true, Some(3), "wrld_1:8");
        assert_eq!(counted.subtitle(), "3 items");
        let zero = instance(true, Some(0), "wrld_1:8");
        assert_eq!(zero.subtitle(), "0 items");
        let unknown = instance(true, None, "wrld_1:8");
        assert_eq!(unknown.subtitle(), "Group");
        let nameless = GroupInstance {
            group_name: String::new(),
            world_name: String::new(),
            ..unknown
        };
        assert_eq!(nameless.subtitle(), "grp_1");
    }

    #[test]
    fn the_titles_fall_back_to_the_instance_tag() {
        let full = instance(true, Some(1), "wrld_1:8");
        assert_eq!(full.world_label(), "World");
        let no_world = GroupInstance {
            world_name: String::new(),
            ..full
        };
        assert_eq!(no_world.world_label(), "wrld_1:8");
    }
}

