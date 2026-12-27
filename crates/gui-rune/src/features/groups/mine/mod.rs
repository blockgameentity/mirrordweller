//! My groups: the list, its order in game, invitations and memberships.

pub mod actions;
pub mod load;
pub mod rows;
pub mod view;

use std::collections::BTreeSet;

use rune::TextEdit;
use serde_json::Value;

use crate::searchpage::replace_bio_symbols;
use crate::store::Load;

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct GroupRow {
    pub id: String,
    pub name: String,
    pub short_code: String,
    pub discriminator: String,
    pub owner_id: String,
    pub icon_url: String,
    pub member_count: Option<i64>,
    /// "visible", "friends" or "hidden".
    pub visibility: String,
    pub representing: bool,
}

impl GroupRow {
    /// Reads a row of any of the group lists, which nest the group differently.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        let nested = &value["group"];
        let mine = &value["myMember"];
        let either = |key: &str| {
            let own = value[key].as_str().filter(|text| !text.is_empty());
            own.or_else(|| nested[key].as_str()).unwrap_or_default().to_owned()
        };
        let id = [&value["groupId"], &value["group_id"], &nested["id"], &value["id"]]
            .into_iter()
            .filter_map(Value::as_str)
            .find(|id| id.starts_with("grp_"))?
            .to_owned();
        let visibility = [
            &value["memberVisibility"],
            &value["visibility"],
            &mine["visibility"],
        ]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|text| !text.is_empty())
        .unwrap_or("visible")
        .to_owned();
        Some(Self {
            id,
            name: replace_bio_symbols(&either("name")),
            short_code: either("shortCode"),
            discriminator: either("discriminator"),
            owner_id: either("ownerId"),
            icon_url: either("iconUrl"),
            member_count: value["memberCount"].as_i64().or_else(|| nested["memberCount"].as_i64()),
            visibility,
            representing: value["isRepresenting"]
                .as_bool()
                .or_else(|| mine["isRepresenting"].as_bool())
                .unwrap_or(false),
        })
    }

    #[must_use]
    pub fn title(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }

    #[must_use]
    pub fn code(&self) -> String {
        match (self.short_code.is_empty(), self.discriminator.is_empty()) {
            (false, false) => format!("{}.{}", self.short_code, self.discriminator),
            (false, true) => self.short_code.clone(),
            _ => String::new(),
        }
    }

    #[must_use]
    pub fn owned_by(&self, user: &str) -> bool {
        !user.is_empty() && self.owner_id == user
    }
}

/// An open room of one of your groups.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Room {
    pub group_id: String,
    pub location: String,
    pub world: String,
    pub people: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Alphabetical,
    Members,
    InGame,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Alphabetical, Sort::Members, Sort::InGame];

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Alphabetical => "dialog.user.groups.sorting.alphabetical",
            Self::Members => "dialog.user.groups.sorting.members",
            Self::InGame => "dialog.user.groups.sorting.in_game",
        }
    }
}

/// The lists of groups you are not simply a member of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Invited,
    Requested,
    Blocked,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Invited, Kind::Requested, Kind::Blocked];

    #[must_use]
    pub fn status(self) -> &'static str {
        match self {
            Self::Invited => "invited",
            Self::Requested => "requested",
            Self::Blocked => "userblocked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Own,
    Joined,
    Pending,
    Blocked,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Own, Section::Joined, Section::Pending, Section::Blocked];

    #[must_use]
    pub fn config_key(self) -> &'static str {
        match self {
            Self::Own => "VRCX_MyGroupsOwnSectionOpen",
            Self::Joined => "VRCX_MyGroupsJoinedSectionOpen",
            Self::Pending => "VRCX_MyGroupsPendingSectionOpen",
            Self::Blocked => "VRCX_MyGroupsBlockedSectionOpen",
        }
    }

    #[must_use]
    pub fn title_key(self) -> &'static str {
        match self {
            Self::Own => "view.my_groups.section_own",
            Self::Joined => "view.my_groups.section_joined",
            Self::Pending => "view.my_groups.section_pending",
            Self::Blocked => "view.my_groups.section_blocked",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mine {
    pub owner: String,
    pub generation: u64,
    pub load: Load,
    /// Invitations, requests and blocks not answered yet on the first read. They stand above
    /// the groups, so the page waits for them instead of moving under the pointer.
    pub waiting: usize,
    pub groups: Vec<GroupRow>,
    pub invited: Vec<GroupRow>,
    pub requested: Vec<GroupRow>,
    pub blocked: Vec<GroupRow>,
    pub search: TextEdit,
    pub sort: Option<Sort>,
    /// Which sections are open, by `Section as usize`.
    pub open: [bool; 4],
    pub editing: bool,
    pub selected: BTreeSet<String>,
    /// The order of the groups in game.
    pub order: Vec<String>,
    pub order_unavailable: Option<String>,
    pub order_saving: bool,
    /// The group being dragged and how far.
    pub drag: Option<(String, f32)>,
    /// A batch is running: done and total.
    pub progress: Option<(u32, u32)>,
    /// The group whose single action is in flight.
    pub busy_row: String,
    pub instances: Vec<Room>,
}

impl Default for Mine {
    fn default() -> Self {
        Self {
            owner: String::new(),
            generation: 0,
            load: Load::Idle,
            waiting: 0,
            groups: Vec::new(),
            invited: Vec::new(),
            requested: Vec::new(),
            blocked: Vec::new(),
            search: TextEdit::default(),
            sort: None,
            open: [true, true, true, false],
            editing: false,
            selected: BTreeSet::new(),
            order: Vec::new(),
            order_unavailable: None,
            order_saving: false,
            drag: None,
            progress: None,
            busy_row: String::new(),
            instances: Vec::new(),
        }
    }
}

impl Mine {
    /// The chosen sort, or the game's order wherever it can be read.
    #[must_use]
    pub fn sort(&self) -> Sort {
        match self.sort {
            Some(sort) if sort != Sort::InGame || self.order_unavailable.is_none() => sort,
            None if self.order_unavailable.is_none() => Sort::InGame,
            _ => Sort::Alphabetical,
        }
    }

    /// Every group in the game's order.
    #[must_use]
    pub fn full_order(&self) -> Vec<String> {
        let ids: Vec<String> = self.groups.iter().map(|group| group.id.clone()).collect();
        crate::groups::normalize_group_order(&self.order, &ids)
    }

    /// The groups the search leaves, sorted.
    #[must_use]
    pub fn visible(&self) -> Vec<&GroupRow> {
        let needle = self.search.text.trim().to_lowercase();
        let mut rows: Vec<&GroupRow> = self
            .groups
            .iter()
            .filter(|group| {
                needle.is_empty()
                    || group.name.to_lowercase().contains(&needle)
                    || group.short_code.to_lowercase().contains(&needle)
            })
            .collect();
        match self.sort() {
            Sort::Alphabetical => rows.sort_by_cached_key(|group| group.title().to_lowercase()),
            Sort::Members => rows.sort_by_cached_key(|group| {
                (group.member_count.unwrap_or(0), group.title().to_lowercase())
            }),
            Sort::InGame => {
                let order = self.full_order();
                rows.sort_by_key(|group| order.iter().position(|id| *id == group.id));
            }
        }
        rows
    }

    #[must_use]
    pub fn can_reorder(&self) -> bool {
        self.editing && self.order_unavailable.is_none() && self.search.text.trim().is_empty()
    }

    pub fn list(&mut self, kind: Kind) -> &mut Vec<GroupRow> {
        match kind {
            Kind::Invited => &mut self.invited,
            Kind::Requested => &mut self.requested,
            Kind::Blocked => &mut self.blocked,
        }
    }

    #[must_use]
    pub fn is_open(&self, section: Section) -> bool {
        self.open[section as usize]
    }
}
