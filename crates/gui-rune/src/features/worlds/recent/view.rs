//! The list of what was viewed, by day.

use std::borrow::Cow;

use rune::{El, TextEdit, col, el, icon, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Spinner,
    TextInput,
};
use vrcx_0_contracts::browse_history::{BrowseHistoryEntityKind, BrowseHistoryItemOutput};

use super::super::dates::{self, Span};
use crate::ui::ClearWhen as _;
use crate::ui::date_range::{focus_calendar, panel, popover};
use super::super::util;
use super::{Line, ask_clear, day_label, lines, load, load_more, remove, set_kind, set_range};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

const HEIGHT: f32 = 48.0;

const KINDS: [(Option<BrowseHistoryEntityKind>, &str); 5] = [
    (None, "all"),
    (Some(BrowseHistoryEntityKind::User), "user"),
    (Some(BrowseHistoryEntityKind::World), "world"),
    (Some(BrowseHistoryEntityKind::Avatar), "avatar"),
    (Some(BrowseHistoryEntityKind::Group), "group"),
];

fn facts(kind: BrowseHistoryEntityKind) -> (Kind, &'static rune::Icon, &'static str) {
    match kind {
        BrowseHistoryEntityKind::User => (Kind::User, &icons::USER, "user"),
        BrowseHistoryEntityKind::World => (Kind::World, &icons::GLOBE, "world"),
        BrowseHistoryEntityKind::Avatar => (Kind::Avatar, &icons::PERSON_STANDING, "avatar"),
        BrowseHistoryEntityKind::Group => (Kind::Group, &icons::USERS, "group"),
    }
}

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let recent = &s.features.worlds.recent;
    let refresh = Button::new(i18n::display("common.actions.refresh"))
        .icon(&icons::REFRESH_CW)
        .variant(ButtonVariant::Neutral)
        .disabled(recent.load == Load::Loading || s.store.me().is_empty())
        .on_press(load)
        .build(k)
        .key("recent-refresh");
    let label = i18n::display("accessibility.more");
    let more = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(|s: &mut State| s.ui.toggle("recent-more"))
        .build(k)
        .key("recent-more-button");
    let clear = if recent.kind.is_none() {
        "browse_history.actions.clear_all"
    } else {
        "browse_history.actions.clear_kind"
    };
    let menu = Menu::new("recent-more")
        .trigger(more)
        .open(s.ui.is_open("recent-more"))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(
            MenuItem::new(i18n::display(clear))
                .icon(&icons::TRASH2)
                .danger(true)
                .disabled(recent.items.is_empty())
                .on_select(ask_clear),
        )
        .build(k, layer);
    vec![refresh, menu]
}

fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let recent = &s.features.worlds.recent;
    let mut items: Vec<El> = KINDS
        .iter()
        .map(|(kind, name)| {
            let kind = *kind;
            ui::chip(
                k,
                &format!("recent-kind-{name}"),
                &i18n::display(&format!("browse_history.filter.{name}")),
                recent.kind == kind,
                move |s: &mut State, _tx| set_kind(s, kind),
            )
        })
        .collect();
    items.push(spacer());
    let hint = i18n::display("browse_history.search_placeholder");
    items.push(
        TextInput::new(&recent.search)
            .placeholder(hint.clone())
            .label(hint)
            .leading_icon(&icons::SEARCH)
            .clear_when_filled(&recent.search.text)
            .width(Some(180.0))
            .on_change(|s: &mut State, _tx| load(s))
            .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.worlds.recent.search })
            .build(k)
            .key("recent-search"),
    );
    items.push(dates_button(s, k, layer));
    ui::filter_bar(items)
}

fn dates_button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let recent = &s.features.worlds.recent;
    let title = i18n::display("browse_history.date_range");
    let label = if crate::instancehistory::is_empty(recent.range) { title.clone() } else { recent.range.label() };
    let trigger = IconButton::new(&icons::CALENDAR)
        .variant(if crate::instancehistory::is_empty(recent.range) {
            IconButtonVariant::GhostMuted
        } else {
            IconButtonVariant::Ghost
        })
        .label(label.clone())
        .help(label)
        .on_press_tx(|s: &mut State, tx| {
            focus_calendar(tx, "recent-dates");
            s.ui.toggle("recent-dates");
            s.features.worlds.recent.picker = dates::picker(s, s.features.worlds.recent.range);
        })
        .build(k)
        .key("recent-dates-button");
    popover(s, k, layer, "recent-dates", title, trigger, || {
        panel(
            k,
            "recent-dates",
            &recent.picker,
            dates::options(s),
            |s| &mut s.features.worlds.recent.picker,
            |s, tx| set_range(s, dates::Range::default(), tx),
            |s, chosen, tx| set_range(s, dates::range_of(chosen), tx),
        )
    })
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let recent = &s.features.worlds.recent;
    let bar = bar(s, k, layer);
    let content = match ui::loading(k, &recent.load, |s: &mut State, _tx| load(s)) {
        Some(state) if recent.items.is_empty() => state,
        _ if recent.items.is_empty() => empty(k, recent.filtered()),
        _ => list(s),
    };
    ui::page("recently-viewed", Some(bar), content)
}

fn empty(k: &Kit, filtered: bool) -> El {
    let (title, detail) = if filtered {
        ("browse_history.no_results_title", "browse_history.no_results_description")
    } else {
        ("browse_history.empty_title", "browse_history.empty_description")
    };
    ui::empty(k, &icons::FOOTPRINTS, &i18n::display(title), &i18n::display(detail), None)
}

fn list(s: &State) -> El {
    let recent = &s.features.worlds.recent;
    let lines = std::rc::Rc::new(lines(&recent.items));
    let more = recent.cursor.is_some();
    let count = lines.len() + usize::from(more);
    let keys = std::rc::Rc::clone(&lines);
    let heads = std::rc::Rc::clone(&lines);
    ui::flow(
        s,
        "recent-list",
        420.0,
        count,
        HEIGHT,
        move |at| !matches!(heads.get(at), Some(Line::Item(_))),
        move |s, at| {
            Cow::Owned(match keys.get(at) {
                Some(Line::Day(day)) => format!("recent-day-{day:?}-{at}"),
                Some(Line::Item(item)) => s.features.worlds.recent.items.get(*item).map_or_else(
                    || format!("recent-gone-{at}"),
                    |item| format!("recent-{:?}-{}", item.entity_kind, item.entity_id),
                ),
                // A new key per page, so reaching the end asks again.
                None => format!("recent-more-{}", s.features.worlds.recent.items.len()),
            })
        },
        move |s, at| {
            let k = ui::kit(s);
            match lines.get(at) {
                Some(Line::Day(day)) => row().w_full().h(HEIGHT).px(12.0).items_end().pb(8.0).child(
                    text(day_label(*day)).font(k.ty.small_medium).color(k.c.text_faint),
                ),
                Some(Line::Item(item)) => match s.features.worlds.recent.items.get(*item) {
                    Some(item) => entry(s, &k, item),
                    None => el(),
                },
                None => end(s, &k),
            }
        },
    )
}

fn end(s: &State, k: &Kit) -> El {
    let content = if s.features.worlds.recent.loading_more {
        Spinner::new().build(k)
    } else {
        Button::new(i18n::display("common.load_more"))
            .variant(ButtonVariant::Ghost)
            .on_press(load_more)
            .build(k)
            .key("recent-load-more")
    };
    col()
        .w_full()
        .h(HEIGHT)
        .center()
        .on_visible(|s: &mut State, visible, _tx| {
            if visible {
                load_more(s);
            }
        })
        .child(content)
}

fn entry(s: &State, k: &Kit, item: &BrowseHistoryItemOutput) -> El {
    let (kind, picture, name) = facts(item.entity_kind);
    let title = if item.title.is_empty() {
        i18n::display(&format!("browse_history.unknown.{name}"))
    } else {
        item.title.clone()
    };
    let mut meta = util::clock(util::ms(&item.last_viewed_at), s.features.worlds.prefs.hour12);
    if item.view_count > 1 {
        meta = format!("{meta} \u{b7} \u{d7}{}", item.view_count);
    }
    let (id, open, gone) = (item.entity_id.clone(), title.clone(), item.entity_id.clone());
    let entity_kind = item.entity_kind;
    let remove_label = i18n::display("browse_history.actions.remove");
    row()
        .w_full()
        .h(HEIGHT)
        .px(4.0)
        .gap(4.0)
        .items_center()
        .child(
            row()
                .key(format!("recent-open-{}", item.entity_id))
                .role("button")
                .label(title.clone())
                .grow(1.0)
                .w(0.0)
                .h(44.0)
                .px(8.0)
                .gap(10.0)
                .items_center()
                .radius(8.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| {
                    crate::shell::inspect(s, kind, &id, &open, tx);
                })
                .child(util::picture(s, k, &item.image_url, (32.0, 32.0), 6.0, picture))
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                        .child(
                            row()
                                .gap(4.0)
                                .items_center()
                                .child(icon(picture, 12.0).color(k.c.icon_muted))
                                .child(text(meta).font(k.ty.small).color(k.c.text_muted)),
                        ),
                ),
        )
        .child(
            IconButton::new(&icons::X)
                .variant(IconButtonVariant::GhostMuted)
                .label(remove_label.clone())
                .help(remove_label)
                .on_press(move |s: &mut State| remove(s, entity_kind, gone.clone()))
                .build(k)
                .key(format!("recent-remove-{}", item.entity_id)),
        )
}
