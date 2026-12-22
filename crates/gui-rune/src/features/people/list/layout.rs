//! The friend table's columns.

use rune_kit::SortDir;

use super::row::SORTABLE;
use crate::features::people::grid::{Keep, Layout};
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

#[derive(Debug)]
pub struct Friends;

impl Layout for Friends {
    const NAME: &'static str = "friend";
    const STORAGE: &'static str = "vrcx-0:table:friendList";
    const COLUMNS: &'static [&'static str] = &COLUMNS;
    const HIDEABLE: &'static [&'static str] = &HIDEABLE;
    const SORTABLE: &'static [&'static str] = &SORTABLE;
    const SORT: (&'static str, SortDir) = ("friendNumber", SortDir::Descending);

    fn label(id: &str) -> String {
        let key = if id == "friendNumber" { "no" } else { id };
        crate::i18n::display(&format!("table.friendList.{key}"))
    }

    fn keep(s: &State) -> &Keep<Self> {
        &s.features.people.list.grid
    }

    fn keep_mut(s: &mut State) -> &mut Keep<Self> {
        &mut s.features.people.list.grid
    }

    fn resorted(s: &mut State) {
        super::refilter(s);
    }
}
