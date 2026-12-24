//! Search, people, dates, type chips and the view switch.

use rune::{El, TextEdit, col, row, spacer, text};
use rune_kit::{IconButtonVariant, Button, ButtonVariant, IconButton, Kit, Popover, SegmentedControl, TextInput};

use super::super::control;
use super::super::kind::Kind;
use super::super::prefs::View;
use super::{dates, menus};
use crate::state::State;
use crate::ui::icons;
use crate::{i18n, ui};

const PEOPLE_SHOWN: usize = 50;

/// The narrowest page whose search and filters share a line.
const ONE_LINE: f32 = 1240.0;

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    if s.features.feed.prefs.view == View::Columns {
        return Vec::new();
    }
    let feed = &s.features.feed;
    let mut field = TextInput::new(&feed.search)
        .label(i18n::display("view.feed.search_placeholder"))
        .placeholder(i18n::display("view.feed.search_placeholder"))
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.feed.search })
        .on_submit(|s: &mut State, _tx| {
            let text = s.features.feed.search.text.clone();
            control::commit_search(s, text);
        })
        .on_change(|s: &mut State, _tx| {
            // Clearing the field ends the search without a key press.
            if s.features.feed.search.text.is_empty() && !s.features.feed.committed.is_empty() {
                control::commit_search(s, String::new());
            }
        })
        ;
    if !feed.search.text.is_empty() {
        field = field.clear_button();
    }
    let search = field
        .build(k)
        .key("feed-search");
    let width = crate::shell::page_width(s);
    let phone = crate::shell::is_phone(s);
    let one_line = width >= ONE_LINE;
    let narrow = width > 0.0 && width < 540.0;
    let search = if one_line {
        search.w(260.0)
    } else if narrow {
        search.grow(1.0).w(0.0).min_w(140.0)
    } else {
        search.grow(1.0).w(0.0).max_w(360.0)
    };
    let first = [search, people(s, k, layer), dates::button(s, k, layer)];
    let mut chips = Vec::new();
    if feed.scoped.is_empty() {
        let label = i18n::display("view.feed.toolbar.grouped_friends_only");
        chips.push(ui::chip(k, "feed-chip-favorites", &label, feed.prefs.favorites_only, |s, _| {
            control::toggle_favorites_only(s);
        }));
    }
    let all = i18n::display("view.feed.toolbar.all_types");
    chips.push(ui::chip(k, "feed-chip-all", &all, feed.prefs.kinds.is_empty(), |s, _| {
        control::set_kinds(s, Vec::new());
    }));
    for kind in Kind::ALL {
        let on = feed.prefs.kinds.contains(&kind);
        let key = format!("feed-chip-{}", kind.key());
        chips.push(ui::chip(k, &key, &kind.label(), on, move |s, _| control::toggle_kind(s, kind)));
    }
    let mut out = if one_line {
        let chips = row().key("feed-chips").pl(8.0).gap(6.0).items_center().children(chips);
        vec![ui::filter_bar(first.into_iter().chain([chips])).key("feed-search-bar").pb(8.0)]
    } else if narrow {
        let px = if phone { 12.0 } else { 20.0 };
        vec![
            ui::filter_bar(first).key("feed-search-bar").px(px).flex_wrap().pb(8.0),
            ui::filter_bar(chips).key("feed-chips").px(px).flex_wrap().pb(8.0),
        ]
    } else {
        vec![
            ui::filter_bar(first.into_iter().chain([spacer()])).key("feed-search-bar").pb(8.0),
            ui::filter_bar(chips).key("feed-chips").flex_wrap().pb(8.0),
        ]
    };
    if !feed.scoped.is_empty() {
        out.push(scoped(s, k));
    }
    out
}

/// The people the feed is narrowed to, each removable.
fn scoped(s: &State, k: &Kit) -> El {
    let chips = s.features.feed.scoped.iter().map(|id| {
        let name = s.store.roster.friends.get(id).map_or_else(|| id.clone(), |f| f.name.clone());
        let id = id.clone();
        Button::new(name)
            .variant(ButtonVariant::Neutral)
            .icon(&icons::X)
            .on_press(move |s: &mut State| {
                let rest = s.features.feed.scoped.iter().filter(|it| **it != id).cloned().collect();
                control::set_scope(s, rest);
            })
            .build(k)
    });
    ui::filter_bar(chips.enumerate().map(|(i, chip)| chip.key(format!("feed-scoped-{i}"))))
        .key("feed-scoped")
        .flex_wrap()
        .pb(8.0)
}

fn people(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let feed = &s.features.feed;
    let count = feed.scoped.len();
    let label = i18n::display("dialog.screenshot_metadata.people");
    let trigger = Button::new(if count == 0 { label.clone() } else { format!("{label} · {count}") })
        .variant(ButtonVariant::Neutral)
        .icon(&icons::USERS)
        .on_press(|s: &mut State| s.ui.toggle("feed-people"))
        .build(k)
        .key("feed-people-button");
    if !s.ui.is_open("feed-people") {
        return trigger;
    }
    let query = feed.people_filter.text.trim().to_lowercase();
    let matching: Vec<_> = s
        .store
        .roster
        .by_name()
        .into_iter()
        .filter(|friend| friend.name.to_lowercase().contains(&query))
        .collect();
    let mut list = col().key("feed-people-list").w_full().max_h(280.0).scroll(Default::default());
    if matching.is_empty() {
        let none = i18n::display("view.feed.search_scope.no_friends");
        list = list.child(text(none).font(k.ty.ui).color(k.c.text_muted).padding(8.0));
    }
    let chosen = matching.iter().filter(|f| feed.scoped.contains(&f.id));
    let others = matching.iter().filter(|f| !feed.scoped.contains(&f.id)).take(PEOPLE_SHOWN);
    for friend in chosen.chain(others) {
        let on = feed.scoped.contains(&friend.id);
        let id = friend.id.clone();
        list = list.child(
            row()
                .key(format!("feed-person-{}", friend.id))
                .role("button")
                .label(friend.name.clone())
                .w_full()
                .h(32.0)
                .px(6.0)
                .gap(8.0)
                .items_center()
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut State| {
                    let mut next = s.features.feed.scoped.clone();
                    match next.iter().position(|it| *it == id) {
                        Some(at) => {
                            next.remove(at);
                        }
                        None => next.push(id.clone()),
                    }
                    control::set_scope(s, next);
                })
                .child(ui::avatar(s, k, friend, 22.0))
                .child(
                    text(friend.name.clone())
                        .font(k.ty.ui)
                        .color(k.c.text_base)
                        .truncate()
                        .grow(1.0)
                        .w(0.0),
                )
                .children(on.then(|| rune::icon(&icons::CHECK, 14.0).color(k.c.text_accent))),
        );
    }
    let filter = TextInput::new(&feed.people_filter)
        .label(i18n::display("view.feed.search_scope.aria_label"))
        .placeholder(i18n::display("view.feed.search_scope.aria_label"))
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.feed.people_filter })
        .build(k)
        .key("feed-people-filter");
    Popover::new("feed-people")
        .label(label)
        .trigger(trigger)
        .open(true)
        .padding(8.0)
        .child(col().w(260.0).gap(6.0).child(filter).child(list))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

/// Beside the page title: the view switch and the view's options.
pub fn header(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let prefs = &s.features.feed.prefs;
    let views = [View::Sentences, View::Table, View::Columns];
    let labels = [
        i18n::display("dialog.user.mutual_friends.view.list"),
        i18n::display("view.feed.modes.table"),
        i18n::display("view.feed.modes.columns"),
    ];
    let selected = views.iter().position(|view| *view == prefs.view);
    let switch = SegmentedControl::new(&labels, selected)
        .label(i18n::display("view.feed.toolbar.view_label"))
        .fit()
        .on_pick(move |s: &mut State, i, _tx| control::set_view(s, views[i]))
        .build(k)
        .key("feed-view");
    let mut out = Vec::new();
    if prefs.persistence_disabled {
        let label = i18n::display("view.feed.feed_persistence_disabled_tooltip");
        out.push(
            IconButton::new(&icons::DATABASE)
                .variant(IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .build(k)
                .key("feed-not-saved"),
        );
    }
    out.push(switch);
    out.extend(menus::view_options(s, k, layer));
    out
}
