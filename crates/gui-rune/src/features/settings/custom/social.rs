//! Recent actions, people hidden from the feed, and which favourite groups
//! count as local favourites.

use rune::{El, TextEdit, Tx, col, text};
use rune_kit::{Checkbox, IconButton, Kit, TextInput};

use crate::features::settings::{change, rows, save, text as drafts};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::ui::{self, icons};

const HIDDEN: &str = "feedHiddenUsers";
const GROUPS: &str = "localFavoriteFriendsGroups";
const MINUTES: &str = "recentActionCooldownMinutes";

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub search: TextEdit,
}

pub fn sync(s: &mut State) {
    let minutes = s.features.settings.prefs.int(MINUTES).clamp(1, 1440);
    s.features.settings.drafts.insert(MINUTES, TextEdit::new(minutes.to_string()));
}

pub fn load(s: &mut State) {
    s.features.settings.custom.social.search = TextEdit::new(String::new());
}

fn save_minutes(s: &mut State, tx: &mut Tx) {
    let typed = drafts::peek(s, MINUTES).text.trim().parse::<i64>().unwrap_or(60);
    change::set(s, MINUTES, typed.clamp(1, 1440).to_string(), tx);
    drafts::sync(s);
}

fn save_list(s: &mut State, name: &str, list: &[String]) {
    match serde_json::to_string(list) {
        Ok(json) => save::save(s, name, json),
        Err(error) => s.ui.toasts.error(error.to_string()),
    }
}

fn hide(s: &mut State, user_id: &str) {
    let mut list = s.features.settings.prefs.list(HIDDEN);
    if !list.iter().any(|known| known == user_id) {
        list.push(user_id.to_owned());
        save_list(s, HIDDEN, &list);
    }
    s.features.settings.custom.social.search = TextEdit::new(String::new());
}

fn unhide(s: &mut State, user_id: &str) {
    let mut list = s.features.settings.prefs.list(HIDDEN);
    list.retain(|known| known != user_id);
    save_list(s, HIDDEN, &list);
}

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let control = match entry.id {
        "social.interaction.recent-action-cooldown" => cooldown(s, k, &label),
        "social.hidden-feed.users" => return Some(hidden(s, k, entry, &label, detail.as_deref())),
        "social.favorites.local-friend-groups" => {
            return Some(favorite_groups(s, k, entry, &label, detail.as_deref()));
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn cooldown(s: &State, k: &Kit, label: &str) -> El {
    let on = s.features.settings.prefs.bool("recentActionCooldownEnabled");
    let toggle = rows::switch(k, "switch:cooldown", label, on, |s, value, tx| {
        change::set(s, "recentActionCooldownEnabled", value.to_string(), tx);
    });
    let minutes = on.then(|| {
        rows::controls([
            rows::input(k, s, MINUTES, label, "", 80.0, save_minutes),
            text("min").font(k.ty.small).color(k.c.text_muted),
            rows::button(k, "cooldown-save", &i18n::display("common.actions.save"), save_minutes),
        ])
    });
    rows::controls(minutes.into_iter().chain([toggle]))
}

fn name_of(s: &State, user_id: &str) -> String {
    s.store
        .roster
        .friends
        .get(user_id)
        .map_or_else(|| user_id.to_owned(), |friend| friend.name.clone())
}

fn hidden(s: &State, k: &Kit, entry: &Entry, label: &str, detail: Option<&str>) -> El {
    let ids = s.features.settings.prefs.list(HIDDEN);
    let search = &s.features.settings.custom.social.search;
    let typed = search.text.trim().to_owned();
    let needle = typed.to_lowercase();
    let mut matches: Vec<(String, String)> = Vec::new();
    if !needle.is_empty() {
        for friend in s.store.roster.by_name() {
            if matches.len() == 8 {
                break;
            }
            let found = friend.name.to_lowercase().contains(&needle) || friend.id == typed;
            if found && !ids.contains(&friend.id) && friend.id != s.store.me() {
                matches.push((friend.id.clone(), friend.name.clone()));
            }
        }
        // Someone who is not a friend can be hidden by their id.
        if matches.is_empty() && typed.starts_with("usr_") && !ids.contains(&typed) {
            matches.push((typed.clone(), typed.clone()));
        }
    }
    let placeholder = i18n::display("view.settings.social.hidden_feed.search_placeholder");
    let field = TextInput::new(search).leading_icon(&icons::SEARCH)
        .label(placeholder.clone())
        .placeholder(placeholder)
        .width(Some(280.0))
        .on_edit(|s: &mut State| &mut s.features.settings.custom.social.search)
        .build(k)
        .key("hidden-search");
    let none = (!needle.is_empty() && matches.is_empty())
        .then(|| rows::note(k, &i18n::display("empty_state.search_no_results")));
    let found = rune::row().gap(4.0).flex_wrap().children(matches.into_iter().map(|(id, name)| {
        ui::chip(k, &format!("hide:{id}"), &name, false, move |s, _tx| hide(s, &id))
    }));
    let listed = ids.iter().map(|id| {
        let name = name_of(s, id);
        let removed = id.clone();
        let remove = i18n::display("view.settings.social.hidden_feed.remove");
        rune::row()
            .key(format!("hidden:{id}"))
            .w_full()
            .gap(8.0)
            .items_center()
            .child(text(name).font(k.ty.ui).color(k.c.text_base).grow(1.0))
            .child(
                IconButton::new(&icons::X)
                    .variant(rune_kit::IconButtonVariant::GhostMuted)
                    .label(remove.clone())
                    .help(remove)
                    .on_press_tx(move |s: &mut State, _tx| unhide(s, &removed))
                    .build(k)
                    .key(format!("unhide:{id}")),
            )
    });
    let empty = ids
        .is_empty()
        .then(|| rows::note(k, &i18n::display("view.settings.social.hidden_feed.empty")));
    let body = col()
        .w_full()
        .gap(6.0)
        .px(if ui::phone() { 8.0 } else { 12.0 })
        .pb(8.0)
        .child(field)
        .children(none)
        .child(found)
        .children(empty)
        .children(listed);
    let head = rows::line(k, s, entry.id, label, detail, rune::row());
    col().w_full().child(head).child(body)
}

/// The groups that can be chosen as `(stored value, shown name)`.
pub fn group_options(s: &State) -> Vec<(String, String)> {
    let favorites = &s.store.favorites;
    let remote = favorites.friend_groups.iter().filter(|group| !group.key.is_empty()).map(|group| {
        let shown = [&group.display_name, &group.name, &group.key]
            .into_iter()
            .find(|name| !name.is_empty())
            .cloned()
            .unwrap_or_default();
        (group.key.clone(), shown)
    });
    let local = favorites.local_friends.keys().map(|name| (format!("local:{name}"), name.clone()));
    remote.chain(local).collect()
}

fn favorite_groups(s: &State, k: &Kit, entry: &Entry, label: &str, detail: Option<&str>) -> El {
    let chosen = s.features.settings.prefs.list(GROUPS);
    let boxes = group_options(s).into_iter().map(|(value, shown)| {
        let on = chosen.contains(&value);
        let key = format!("group:{value}");
        Checkbox::new(on)
            .label(shown)
            .on_toggle_tx(move |s: &mut State, _tx| {
                let mut list = s.features.settings.prefs.list(GROUPS);
                list.retain(|known| *known != value);
                if !on {
                    list.push(value.clone());
                }
                save_list(s, GROUPS, &list);
            })
            .build(k)
            .key(key)
    });
    let mut boxes: Vec<El> = boxes.collect();
    if boxes.is_empty() {
        boxes.push(rows::note(k, &i18n::display("view.settings.general.favorites.group_placeholder")));
    }
    rows::stacked(k, s, entry.id, label, detail, ui::ticks(boxes))
}
