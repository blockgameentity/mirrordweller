//! Friends, out of the shared roster: instant, and with where each one is.

use super::matching::{Folded, score};
use super::model::{Item, Target};
use crate::entitydialog::Kind;
use crate::features::now::info::world_name;
use crate::i18n;
use crate::location::parse_location;
use crate::quicksearch::{EntityType, HistoryEntry};
use crate::state::State;
use crate::store::{Friend, Place, Presence};

/// A match in a note ranks below any match in the name.
const NOTE_SCORE: u32 = 200;

/// Status and place in one line.
fn whereabouts(s: &State, friend: &Friend) -> String {
    let place = match &friend.presence {
        Presence::Offline => return i18n::display("location.offline"),
        Presence::Website => i18n::t("ui.command.website", "On the website"),
        Presence::InGame(Place::Private) => i18n::display("location.private"),
        Presence::InGame(Place::Traveling) => i18n::display("location.traveling"),
        Presence::InGame(Place::Instance(tag)) => {
            let world = world_name(s, tag, Some(&friend.extra));
            let access = crate::accesstype::name(&parse_location(tag).access_type_name);
            if access.is_empty() { world } else { format!("{world} \u{b7} {access}") }
        }
        Presence::InGame(Place::Unknown) => i18n::display("view.settings.notifications.notifications.conditions.inside_vrchat"),
    };
    format!("{} \u{b7} {place}", crate::ui::status_name(&friend.status))
}

#[must_use]
pub fn item(s: &State, friend: &Friend) -> Item {
    let mut item = Item::new(Target::Entity(Kind::User, friend.id.clone()), friend.name.clone())
        .detail(whereabouts(s, friend));
    item.image.clone_from(&friend.icon_url);
    item.status = (friend.presence != Presence::Offline).then(|| friend.status.clone());
    item.reachable = matches!(friend.presence, Presence::InGame(_));
    item.join = friend.instance().map(str::to_owned);
    item.favorite = s.store.favorites.is_friend_favorite(&friend.id);
    item
}

/// Friends whose name, or whose note or memo, matches.
#[must_use]
pub fn search(s: &State, needle: &Folded, notes: bool) -> Vec<(u32, Item)> {
    let found = &s.features.command.remote.notes;
    s.store
        .roster
        .friends
        .values()
        .filter_map(|friend| {
            let named = score(needle, &Folded::new(&friend.name));
            // People who are around come first among equal names.
            let around = if friend.instance().is_some() {
                20
            } else if friend.online() {
                10
            } else {
                0
            };
            if let Some(named) = named {
                return Some((named + around, item(s, friend)));
            }
            let (memo, note) = found.get(&friend.id).filter(|_| notes)?;
            // The answer may be for an earlier query: check again.
            let held = |text: &str| score(needle, &Folded::new(text)).is_some();
            let line = if held(memo) {
                i18n::labelled(i18n::display("dialog.user.info.memo"), memo)
            } else if held(note) {
                i18n::labelled(i18n::display("dialog.user.info.note"), note)
            } else {
                return None;
            };
            let mut row = item(s, friend);
            row.detail = line.replace('\n', " ");
            Some((NOTE_SCORE + around, row))
        })
        .collect()
}

/// Friends standing somewhere that can be joined, the likeliest wanted first.
#[must_use]
pub fn joinable(s: &State, limit: usize) -> Vec<Item> {
    let mut there: Vec<&Friend> = s
        .store
        .roster
        .friends
        .values()
        .filter(|friend| friend.instance().is_some() && friend.status != "busy")
        .collect();
    there.sort_by_key(|friend| {
        (
            !s.store.favorites.is_friend_favorite(&friend.id),
            friend.status != "join me",
            friend.name.to_lowercase(),
        )
    });
    there.into_iter().take(limit).map(|friend| item(s, friend)).collect()
}

/// A row of the history: a friend shows as they are now.
#[must_use]
pub fn recent(s: &State, entry: &HistoryEntry) -> Item {
    if let Some(friend) = s.store.roster.friends.get(&entry.id) {
        return item(s, friend);
    }
    let kind = match entry.kind {
        EntityType::Friend => Kind::User,
        EntityType::Avatar => Kind::Avatar,
        EntityType::World => Kind::World,
        EntityType::Group => Kind::Group,
    };
    let what = i18n::display(match kind {
        Kind::World => "view.search.world.header",
        Kind::Group => "view.search.group.header",
        Kind::Avatar => "view.search.avatar.header",
        Kind::User => "view.search.user.header",
    });
    let name = if entry.name.trim().is_empty() {
        what.clone()
    } else {
        entry.name.clone()
    };
    let mut item = Item::new(Target::Entity(kind, entry.id.clone()), name).detail(what);
    item.image.clone_from(&entry.image_url);
    item
}
