//! The friend table's columns.

use super::row::SORTABLE;
use crate::ui::table_layout::Format;
use crate::ui::table_layout::kit::{Kept, Persisted};
use crate::state::State;

/// Every column, by the ids the web table used.
pub const COLUMNS: [&str; 16] = [
    "bulkSelect", "friendNumber", "avatar", "displayName", "rank", "status", "language", "bioLink",
    "joinCount", "timeTogether", "lastSeen", "mutualFriends", "lastActivity", "lastLogin",
    "dateJoined", "unfriend",
];

/// Columns the user can hide: the number and name stay, selection is a mode.
const HIDEABLE: [&str; 13] = [
    "avatar", "rank", "status", "language", "bioLink", "joinCount", "timeTogether", "lastSeen",
    "mutualFriends", "lastActivity", "lastLogin", "dateJoined", "unfriend",
];

#[derive(Debug, Clone, Copy, Default)]
pub struct Friends;

const FORMAT: Format = Format {
    columns: &COLUMNS,
    hideable: &HIDEABLE,
    sortable: &SORTABLE,
    first: &["bulkSelect"],
    default_sort: Some(("friendNumber", true)),
    ..Format::DEFAULT
};

impl Friends {
    pub const STORAGE: &'static str = "vrcx-0:table:friendList";
}

impl Persisted for Friends {
    fn name(self) -> &'static str {
        "friend"
    }

    fn storage(self) -> String {
        Self::STORAGE.to_owned()
    }

    fn format(self) -> &'static Format {
        &FORMAT
    }

    fn label(self, id: &str) -> String {
        let key = if id == "friendNumber" { "no" } else { id };
        crate::i18n::display(&format!("table.friendList.{key}"))
    }

    fn sort_label(self, id: &str) -> String {
        match id {
            "friendNumber" => crate::i18n::display("dialog.user.mutual_friends.sorting.friend_order"),
            _ => self.label(id),
        }
    }

    fn kept(self, s: &State) -> &Kept<Self> {
        &s.features.people.list.grid
    }

    fn kept_mut(self, s: &mut State) -> &mut Kept<Self> {
        &mut s.features.people.list.grid
    }

    fn resorted(self, s: &mut State) {
        super::refilter(s);
    }
}
