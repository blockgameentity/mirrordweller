//! The friends list's settings, read from the rows React used.

use serde_json::Value;

use crate::shell::config;
use crate::shell::slice::Shell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Alphabetical,
    Status,
    PrivateToBottom,
    LastActive,
    LastSeen,
    TimeInInstance,
    Location,
}

impl Sort {
    pub const ALL: [Self; 7] = [
        Self::Alphabetical,
        Self::Status,
        Self::PrivateToBottom,
        Self::LastActive,
        Self::LastSeen,
        Self::TimeInInstance,
        Self::Location,
    ];

    /// The value the config row holds.
    #[must_use]
    pub fn stored(self) -> &'static str {
        match self {
            Self::Alphabetical => "Sort Alphabetically",
            Self::Status => "Sort by Status",
            Self::PrivateToBottom => "Sort Private to Bottom",
            Self::LastActive => "Sort by Last Active",
            Self::LastSeen => "Sort by Last Seen",
            Self::TimeInInstance => "Sort by Time in Instance",
            Self::Location => "Sort by Location",
        }
    }

    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Alphabetical => "view.settings.appearance.side_panel.sorting.alphabetical",
            Self::Status => "view.settings.appearance.side_panel.sorting.status",
            Self::PrivateToBottom => "view.settings.appearance.side_panel.sorting.private_to_bottom",
            Self::LastActive => "view.settings.appearance.side_panel.sorting.last_active",
            Self::LastSeen => "view.settings.appearance.side_panel.sorting.last_seen",
            Self::TimeInInstance => "view.settings.appearance.side_panel.sorting.time_in_instance",
            Self::Location => "view.settings.appearance.side_panel.sorting.location",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sort| sort.stored() == value)
    }
}

pub const SORT_KEYS: [&str; 3] = ["sidebarSortMethod1", "sidebarSortMethod2", "sidebarSortMethod3"];
pub const GROUP_BY_INSTANCE: &str = "sidebarGroupByInstance";
pub const HIDE_GROUPED: &str = "isHideFriendsInSameInstance";
pub const INSTANCE_ABOVE: &str = "isSameInstanceAboveFavorites";
pub const SPLIT_FAVORITES: &str = "isSidebarDivideByFriendGroup";
pub const COMPACT: &str = "sidebarCompactRows";
pub const FAVORITE_GROUPS: &str = "sidebarFavoriteGroups";
pub const GROUP_ORDER: &str = "sidebarFavoriteGroupOrder";
pub const COLLAPSED_GROUPS: &str = "sidebarCollapsedGroupIds";
pub const SHOW_GROUP_INSTANCES: &str = "sidebarShowGroupInstances";
pub const HIDE_EMPTY_INSTANCES: &str = "sidebarHideEmptyGroupInstances";

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub group_by_instance: bool,
    pub hide_grouped: bool,
    pub instance_above: bool,
    pub split_favorites: bool,
    pub compact: bool,
    pub sorts: [Option<Sort>; 3],
    /// Empty means every favourite group.
    pub favorite_groups: Vec<String>,
    pub group_order: Vec<String>,
    pub show_group_instances: bool,
    pub hide_empty_instances: bool,
    pub show_age_gated: bool,
    pub show_instance_id: bool,
    pub random_colours: bool,
    pub random_colour_style: String,
    pub trust_colors: Value,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            group_by_instance: true,
            hide_grouped: true,
            instance_above: false,
            split_favorites: false,
            compact: false,
            sorts: [Some(Sort::Status), Some(Sort::Alphabetical), None],
            favorite_groups: Vec::new(),
            group_order: Vec::new(),
            show_group_instances: true,
            hide_empty_instances: true,
            show_age_gated: true,
            show_instance_id: false,
            random_colours: false,
            random_colour_style: "classic".to_owned(),
            trust_colors: Value::Null,
        }
    }
}

impl Prefs {
    #[must_use]
    pub fn read(sh: &Shell) -> Self {
        let base = Self::default();
        let sorts = std::array::from_fn(|index| {
            config::get(sh, SORT_KEYS[index]).map_or(base.sorts[index], Sort::parse)
        });
        Self {
            group_by_instance: config::flag(sh, GROUP_BY_INSTANCE, true),
            hide_grouped: config::flag(sh, HIDE_GROUPED, true),
            instance_above: config::flag(sh, INSTANCE_ABOVE, false),
            split_favorites: config::flag(sh, SPLIT_FAVORITES, false),
            compact: config::flag(sh, COMPACT, false),
            sorts,
            favorite_groups: config::list(sh, FAVORITE_GROUPS),
            group_order: config::list(sh, GROUP_ORDER),
            show_group_instances: config::flag(sh, SHOW_GROUP_INSTANCES, true),
            hide_empty_instances: config::flag(sh, HIDE_EMPTY_INSTANCES, true),
            show_age_gated: config::flag(sh, "VRCX_isAgeGatedInstancesVisible", true),
            show_instance_id: config::flag(sh, "VRCX_showInstanceIdInLocation", false),
            random_colours: config::flag(sh, "randomUserColours", false),
            random_colour_style: config::get(sh, "randomUserColourStyle")
                .unwrap_or("classic")
                .to_owned(),
            trust_colors: config::get(sh, "trustColor")
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_default(),
        }
    }
}
