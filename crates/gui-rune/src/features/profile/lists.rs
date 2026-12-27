//! The tabs: which one is open, what each holds and how it is asked for.

use std::collections::HashMap;

use rune::{TextEdit, Tx};
use serde_json::Value;

use super::fetch::fetch;
use super::load::is_me;
use super::model::{array, flag, number, text};
use super::{activity, tab_history};
use crate::state::State;
use crate::store::Load;

/// Rows of a list shown at a time.
pub(super) const PAGE: usize = 50;
/// A runaway account should not be paged for ever.
pub(super) const LIMIT: usize = 3000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Tab {
    #[default]
    Info,
    Mutual,
    Groups,
    Worlds,
    FavoriteWorlds,
    Avatars,
    Activity,
    Feed,
    Instances,
    Json,
}

impl Tab {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Mutual => "mutual",
            Self::Groups => "groups",
            Self::Worlds => "worlds",
            Self::FavoriteWorlds => "favorite-worlds",
            Self::Avatars => "avatars",
            Self::Activity => "activity",
            Self::Feed => "feed",
            Self::Instances => "instance-history",
            Self::Json => "json",
        }
    }
}

/// The tabs offered: your own changes are not in the feed.
pub(super) fn offered(me: bool, opted_out: bool) -> Vec<Tab> {
    let mut tabs = vec![Tab::Info];
    if !me && !opted_out {
        tabs.push(Tab::Mutual);
    }
    tabs.extend([Tab::Groups, Tab::Worlds]);
    if !me {
        tabs.push(Tab::FavoriteWorlds);
    }
    tabs.push(Tab::Avatars);
    if !me {
        tabs.extend([Tab::Activity, Tab::Feed]);
    }
    tabs.extend([Tab::Instances, Tab::Json]);
    tabs
}

pub(super) fn opted_out(s: &State) -> bool {
    s.store.session.as_ref().is_some_and(|me| flag(&me.user, "hasSharedConnectionsOptOut"))
}

/// The open tab, or Info when this person has no such tab.
pub(super) fn current(s: &State) -> Tab {
    let tab = s.features.profile.tab;
    if offered(is_me(s), opted_out(s)).contains(&tab) { tab } else { Tab::Info }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Rows {
    pub load: Load,
    pub rows: Vec<Value>,
}

#[derive(Debug, Clone)]
pub(super) struct Lists {
    data: HashMap<Tab, Rows>,
    counts: HashMap<Tab, usize>,
    pub search: HashMap<Tab, TextEdit>,
    shown: HashMap<Tab, usize>,
    pub favorite_groups: Vec<Value>,
    /// Empty shows every favourite world group together.
    pub favorite_group: String,
    pub mutual_sort: &'static str,
    /// Empty until chosen: your own page follows the in-game order.
    pub group_sort: &'static str,
    pub world_sort: &'static str,
    pub world_ascending: bool,
    pub release: &'static str,
    pub avatar_sort: &'static str,
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            data: HashMap::new(),
            counts: HashMap::new(),
            search: HashMap::new(),
            shown: HashMap::new(),
            favorite_groups: Vec::new(),
            favorite_group: String::new(),
            mutual_sort: "alphabetical",
            group_sort: "",
            world_sort: "updated",
            world_ascending: false,
            release: "all",
            avatar_sort: "",
        }
    }
}

impl Lists {
    pub(super) fn get(&self, tab: Tab) -> Option<&Rows> {
        self.data.get(&tab)
    }

    pub(super) fn count(&self, tab: Tab) -> Option<usize> {
        match self.data.get(&tab) {
            Some(rows) if rows.load == Load::Ready => Some(rows.rows.len()),
            _ => self.counts.get(&tab).copied(),
        }
    }

    pub(super) fn limit(&self, tab: Tab) -> usize {
        self.shown.get(&tab).copied().unwrap_or(PAGE)
    }

    pub(super) fn more(&mut self, tab: Tab) {
        let next = self.limit(tab) + PAGE;
        self.shown.insert(tab, next);
    }

    pub(super) fn query(&self, tab: Tab) -> String {
        self.search.get(&tab).map(|edit| edit.text.trim().to_lowercase()).unwrap_or_default()
    }

    pub(super) fn forget(&mut self) {
        self.data.clear();
        self.counts.clear();
        self.favorite_groups.clear();
    }

    /// Drops what was on its way: its answer will not be taken.
    pub(super) fn settle(&mut self) {
        self.data.retain(|_, rows| rows.load == Load::Ready);
    }

    /// Replaces the rows of `tab`, as a load does.
    pub(super) fn set(&mut self, tab: Tab, load: Load, rows: Vec<Value>) {
        self.data.insert(tab, Rows { load, rows });
    }

    pub(super) fn remote_counts(&mut self, counts: &Value) {
        for (tab, key) in [
            (Tab::Mutual, "mutualFriends"),
            (Tab::Groups, "groups"),
            (Tab::Worlds, "worlds"),
            (Tab::FavoriteWorlds, "favoriteWorlds"),
            (Tab::Avatars, "avatars"),
        ] {
            if let Some(count) = counts.get(key).and_then(Value::as_u64) {
                self.counts.insert(tab, usize::try_from(count).unwrap_or(0));
            }
        }
    }
}

pub(super) fn choose(s: &mut State, tab: Tab, tx: &mut Tx) {
    s.features.profile.tab = tab;
    open_tab(s, tx);
}

/// Loads what the open tab needs, unless it is here or on its way.
pub(super) fn open_tab(s: &mut State, tx: &mut Tx) {
    match current(s) {
        Tab::Info | Tab::Json => {}
        Tab::Activity => activity::open(s),
        Tab::Feed => tab_history::open_feed(s),
        Tab::Instances => tab_history::open_instances(s),
        tab => {
            let idle = s.features.profile.lists.get(tab).is_none_or(|rows| rows.load == Load::Idle);
            if idle {
                fetch(s, tab, tx);
            }
        }
    }
}

/// What a row is called, wherever it came from.
pub(super) fn name_of(row: &Value) -> &str {
    super::model::first(row, &["displayName", "name", "worldName", "groupName", "avatarName"])
}

pub(super) fn matches(row: &Value, query: &str) -> bool {
    query.is_empty()
        || [
            "displayName",
            "name",
            "worldName",
            "groupName",
            "avatarName",
            "authorName",
            "description",
            "id",
        ]
        .iter()
        .any(|key| text(row, key).to_lowercase().contains(query))
}

pub(super) fn group_id(row: &Value) -> &str {
    let explicit = super::model::first(row, &["groupId", "group_id"]);
    if !explicit.is_empty() {
        return explicit;
    }
    let id = text(row, "id");
    if id.starts_with("grp_") { id } else { "" }
}

/// Which part of the groups `row` is in: their own, those we share, and the rest.
pub(super) fn group_part(s: &State, row: &Value) -> usize {
    let owner = super::model::first(row, &["ownerId", "owner_id"]);
    match () {
        () if owner == s.features.profile.id => 0,
        () if !is_me(s) && super::model::flag(row, "mutualGroup") => 1,
        () => 2,
    }
}

/// The rows of `tab`, searched, filtered and sorted as chosen.
pub(super) fn visible(s: &State, tab: Tab) -> Vec<Value> {
    let lists = &s.features.profile.lists;
    let Some(data) = lists.get(tab) else { return Vec::new() };
    let query = lists.query(tab);
    let mut rows: Vec<Value> =
        data.rows.iter().filter(|row| matches(row, &query)).cloned().collect();
    let by_name = |a: &Value, b: &Value| name_of(a).to_lowercase().cmp(&name_of(b).to_lowercase());
    match tab {
        Tab::Mutual => {
            let order: HashMap<&str, usize> = s
                .store
                .session
                .as_ref()
                .map(|me| array(&me.user, "friends"))
                .unwrap_or_default()
                .iter()
                .enumerate()
                .filter_map(|(index, id)| Some((id.as_str()?, index)))
                .collect();
            let active = |row: &Value| {
                let friend = s.store.roster.friends.get(text(row, "id"));
                friend.map_or_else(
                    || text(row, "last_activity").to_owned(),
                    |friend| {
                        let last = friend.extra.get("last_activity").and_then(Value::as_str);
                        last.unwrap_or_default().to_owned()
                    },
                )
            };
            match lists.mutual_sort {
                "lastActive" => rows.sort_by(|a, b| active(b).cmp(&active(a)).then_with(|| by_name(a, b))),
                "friendOrder" => rows.sort_by(|a, b| {
                    let at = |row: &Value| order.get(text(row, "id")).copied().unwrap_or(usize::MAX);
                    at(a).cmp(&at(b)).then_with(|| by_name(a, b))
                }),
                _ => rows.sort_by(by_name),
            }
        }
        Tab::Groups => {
            match group_sort(s) {
                "members" => rows.sort_by(|a, b| {
                    number(b, "memberCount").cmp(&number(a, "memberCount")).then_with(|| by_name(a, b))
                }),
                "inGame" => {
                    let order = in_game_order(s);
                    let at = |row: &Value| {
                        order.iter().position(|id| id == group_id(row)).unwrap_or(usize::MAX)
                    };
                    rows.sort_by(|a, b| at(a).cmp(&at(b)).then_with(|| by_name(a, b)));
                }
                _ => rows.sort_by(by_name),
            }
            // Drawn in these parts, and only so many at a time.
            rows.sort_by_key(|row| group_part(s, row));
        }
        Tab::Avatars => {
            if !["all", "licensed"].contains(&lists.release) {
                rows.retain(|row| text(row, "releaseStatus") == lists.release);
            }
            let by = |key: &'static str, other: &'static str| {
                move |a: &Value, b: &Value| {
                    super::model::first(b, &[key, other]).cmp(super::model::first(a, &[key, other]))
                }
            };
            match super::fetch::avatar_sort(s) {
                "update" => rows.sort_by(by("updated_at", "updatedAt")),
                "createdAt" => rows.sort_by(by("created_at", "createdAt")),
                _ => rows.sort_by(by_name),
            }
        }
        Tab::FavoriteWorlds => {
            let group = &lists.favorite_group;
            if query.is_empty() && !group.is_empty() {
                rows.retain(|row| text(row, "$favoriteGroupKey") == group);
            }
        }
        _ => {}
    }
    rows
}

pub(super) fn group_sort(s: &State) -> &'static str {
    let chosen = s.features.profile.lists.group_sort;
    match chosen {
        "" if is_me(s) => "inGame",
        "" => "alphabetical",
        "inGame" if !is_me(s) => "alphabetical",
        other => other,
    }
}

/// The group order set in the game.
fn in_game_order(s: &State) -> Vec<String> {
    s.features.profile.group_order.clone()
}
