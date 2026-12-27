//! The list's own menus: bulk mode, search fields and a friend's right click.

use rune::{El, Tx, el};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, MenuItem, context_menu};

use super::row::SCOPES;
use super::loads::{mutual_blocked, start_mutual};
use super::{actions, page, refilter};
use crate::features::people::grid_menu::menu;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Turns selection for bulk unfriending on or off; leaving forgets the selection.
pub fn set_bulk(s: &mut State, on: bool) {
    s.ui.open = None;
    let list = &mut s.features.people.list;
    list.bulk = on;
    if !on {
        list.selected.clear();
    }
}


fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        s.features.people.list.menu = None;
        act(s, tx);
    })
}

pub fn more(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("accessibility.more"))
        .on_press(|s: &mut State| s.ui.toggle("people-more"))
        .build(k)
        .key("people-more-button");
    let signed_out = s.store.me().is_empty();
    let blocked = mutual_blocked(s);
    let mutual = item(i18n::display("view.friend_list.load_mutual_friends"), start_mutual)
        .icon(&icons::WAYPOINTS)
        .disabled(blocked.is_some())
        .description(blocked.unwrap_or_else(|| i18n::t(
            "ui.people.load_mutual_help",
            "Counts the friends you share with each. Takes a long while.",
        )));
    let mut menu = menu(s, "people-more".to_owned(), trigger);
    if crate::ui::phone() {
        let details = item(page::details_label(s), |s, _| super::loads::start_profiles(s))
            .icon(&icons::USER_ROUND)
            .disabled(signed_out)
            .description(page::details_help());
        menu = menu.item(details);
    }
    menu = menu.item(mutual);
    if !signed_out {
        let bulk = i18n::display("view.friend_list.bulk_unfriend");
        menu = menu.item(item(bulk, |s, _| set_bulk(s, true)).icon(&icons::USER_MINUS));
    }
    menu.build(k, layer)
}

pub fn scopes(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chosen = &s.features.people.list.scopes;
    let label = i18n::display("view.friend_list.search_scope");
    let label = match chosen.len() {
        0 => label,
        n => format!("{label} ({n})"),
    };
    let toggle = |s: &mut State| s.ui.toggle("people-scopes");
    // A phone keeps the line for the words searched for.
    let trigger = if crate::ui::phone() && chosen.is_empty() {
        IconButton::new(&icons::LIST_FILTER)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.clone())
            .help(label)
            .on_press(toggle)
            .build(k)
    } else {
        let label = if crate::ui::phone() { chosen.len().to_string() } else { label };
        Button::new(label).icon(&icons::LIST_FILTER).variant(ButtonVariant::Neutral).on_press(toggle).build(k)
    }
    .key("people-scopes-button");
    let mut menu = menu(s, "people-scopes".to_owned(), trigger);
    for (id, key) in SCOPES {
        let on = chosen.contains(&id);
        // Stays open: several fields are usually ticked together.
        menu = menu.item(
            MenuItem::new(i18n::display(key)).checked(on).on_select(move |s: &mut State| {
                let scopes = &mut s.features.people.list.scopes;
                if scopes.contains(&id) {
                    scopes.retain(|scope| *scope != id);
                } else {
                    scopes.push(id);
                }
                refilter(s);
            }),
        );
    }
    menu.build(k, layer)
}

pub fn friend(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let list = &s.features.people.list;
    let press = list.menu.as_ref().map(|(_, press)| *press);
    let id = list.menu.as_ref().map(|(id, _)| id.clone()).unwrap_or_default();
    let mut menu = context_menu("people-row", el().key("people-row-anchor"), press)
        .on_close(|s: &mut State| s.features.people.list.menu = None);
    if press.is_some() {
        let gone = id.clone();
        menu = crate::shell::friend_menu(s, k, menu, &id)
            .separator()
            .item(
                item(i18n::display("view.friends.modal.unfriend"), move |s, _| {
                    actions::ask_unfriend(s, &gone);
                })
                .icon(&icons::USER_MINUS)
                .danger(true),
            );
    }
    menu.build(k, layer)
}

