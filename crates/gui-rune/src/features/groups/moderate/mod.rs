//! The moderation desk: pick a group you moderate, then act on its members,
//! bans, invites, requests, blocks and logs.

pub mod actions;
pub mod bulk;
pub mod cells;
pub mod grid;
pub mod grid_menu;
pub mod import;
pub mod load;
pub mod logs;
pub mod logs_view;
pub mod phone;
pub mod record;
pub mod reports;
pub mod table;
pub mod view;

use std::collections::{BTreeSet, HashSet};

use rune::TextEdit;
use serde_json::Value;

use crate::features::groups::host::{str_of, strings};
use crate::store::Load;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Members,
    Bans,
    Invites,
    Requests,
    Blocked,
    Logs,
}

impl Tab {
    pub const ALL: [Tab; 6] =
        [Tab::Members, Tab::Bans, Tab::Invites, Tab::Requests, Tab::Blocked, Tab::Logs];

    /// The name used in file names.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Members => "members",
            Self::Bans => "bans",
            Self::Invites => "invites",
            Self::Requests => "requests",
            Self::Blocked => "blocked",
            Self::Logs => "logs",
        }
    }

    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Members => "dialog.group_member_moderation.members",
            Self::Bans => "dialog.group_member_moderation.bans",
            Self::Invites => "dialog.group_member_moderation.invites",
            Self::Requests => "dialog.group_member_moderation.join_requests",
            Self::Blocked => "dialog.group_member_moderation.blocked_requests",
            Self::Logs => "dialog.group_member_moderation.logs",
        }
    }

    /// Any one of these opens the tab.
    #[must_use]
    pub fn permissions(self) -> &'static [&'static str] {
        match self {
            Self::Members => &[
                "group-members-manage",
                "group-members-remove",
                "group-bans-manage",
                "group-roles-assign",
            ],
            Self::Bans | Self::Blocked => &["group-bans-manage"],
            Self::Invites => &["group-invites-manage"],
            Self::Requests => &["group-members-manage"],
            Self::Logs => &["group-audit-view"],
        }
    }
}

/// Whether the signed-in user holds `permission` in this group profile.
#[must_use]
pub fn can(profile: &Value, permission: &str) -> bool {
    let has = |list: &Value| strings(list).iter().any(|it| it == "*" || it == permission);
    let mine = &profile["myMember"];
    if has(&mine["permissions"]) {
        return true;
    }
    let role_ids = strings(&mine["roleIds"]);
    profile["roles"].as_array().is_some_and(|roles| {
        roles
            .iter()
            .any(|role| role_ids.iter().any(|id| id == str_of(role, "id")) && has(&role["permissions"]))
    })
}

#[must_use]
pub fn allowed(profile: &Value, tab: Tab) -> bool {
    tab.permissions().iter().any(|permission| can(profile, permission))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModGroup {
    pub id: String,
    pub name: String,
    pub icon_url: String,
    pub member_count: Option<i64>,
}

/// The rows of one tab.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub load: Load,
    pub generation: u64,
    pub rows: Vec<Value>,
    pub selected: BTreeSet<String>,
    pub filter: TextEdit,
}

/// How the members are asked for.
#[derive(Debug, Clone, Default)]
pub struct MemberQuery {
    pub search: TextEdit,
    pub oldest_first: bool,
    pub role: String,
    pub has_more: bool,
    pub loading_more: bool,
    /// Counts keystrokes, so only the last one searches.
    pub typed: u64,
}

impl MemberQuery {
    #[must_use]
    pub fn searching(&self) -> bool {
        !self.search.text.trim().is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Moderate {
    pub owner: String,
    pub groups_load: Load,
    pub groups: Vec<ModGroup>,
    /// Some groups' permissions could not be read.
    pub degraded: bool,
    /// The chosen group.
    pub group_id: String,
    /// Grows with every choice, so late answers are dropped.
    pub generation: u64,
    pub profile: Value,
    pub profile_load: Load,
    pub tab: Tab,
    pub tables: [Table; 6],
    /// Each tab's columns and sorting.
    pub grids: grid::Grids,
    pub members: MemberQuery,
    /// The user whose single action is in flight.
    pub busy_row: String,
    /// A bulk action is running: done and total.
    pub progress: Option<(u32, u32)>,
    pub note: TextEdit,
    pub roles: BTreeSet<String>,
    pub logs: logs::Logs,
    pub import: Option<import::Import>,
    /// Ids of ban import failures already listed.
    pub import_seen: HashSet<String>,
    /// The room the page last had, to fit a small window.
    pub size: (f32, f32),
}

/// How wide the group rail is.
pub const RAIL: f32 = 220.0;

impl Moderate {
    /// No room for the group rail beside the desk.
    #[must_use]
    pub fn narrow(&self) -> bool {
        self.size.0 > 0.0 && self.size.0 < 640.0
    }

    /// The desk is too narrow for a table: its rows take two lines, as on a phone.
    #[must_use]
    pub fn listed(&self) -> bool {
        crate::ui::phone() || (self.size.0 > 0.0 && self.size.0 - if self.narrow() { 0.0 } else { RAIL } < 640.0)
    }

    /// Too little height to hold the header, the tabs and a list at once.
    #[must_use]
    pub fn short(&self) -> bool {
        self.size.1 > 0.0 && self.size.1 < 600.0
    }

    #[must_use]
    pub fn table(&self) -> &Table {
        &self.tables[self.tab as usize]
    }

    pub fn table_mut(&mut self) -> &mut Table {
        &mut self.tables[self.tab as usize]
    }

    /// Whether `tab` can be opened in the chosen group.
    #[must_use]
    pub fn allows(&self, tab: Tab) -> bool {
        allowed(&self.profile, tab)
    }
}

#[cfg(test)]
mod tests {
    use super::Moderate;

    #[test]
    fn a_portrait_screen_gets_two_line_rows() {
        let at = |width: f32| Moderate { size: (width, 1700.0), ..Moderate::default() }.listed();
        assert!(at(745.0), "beside the rail there are 525 points left");
        assert!(at(500.0), "no rail, but no room either");
        assert!(!at(1420.0));
        assert!(!at(0.0), "not laid out yet");
    }
}
