//! The Visited page: what to show, whose, and the list beside the details.

use rune::{El, TextEdit, Tx, col, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Popover, TextInput,
};

use super::super::dates::{self, Span};
use crate::ui::ClearWhen as _;
use crate::ui::date_range::{focus_calendar, panel, popover};
use super::model::Sort;
use super::super::visit;
use super::{PLACE, day_view, list, people, set_mode, set_range, set_target};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

/// Below this the list and the details take turns.
pub(super) const SPLIT: f32 = 640.0;
/// The list beside the details: wider where the window has room to spare.
pub(super) fn list_width(page: f32) -> f32 {
    if page >= 1500.0 {
        460.0
    } else if page >= 760.0 {
        360.0
    } else {
        320.0
    }
}

pub fn actions(s: &State, k: &Kit) -> Vec<El> {
    let page = &s.features.worlds.visited;
    let busy = page.load == Load::Loading || page.day.load == Load::Loading;
    vec![
        ui::refresh_button(k, "visited-refresh", busy || page.target(s.store.me()).is_empty(), |s, _| super::refresh(s)),
    ]
}

fn picker(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.visited;
    let label = if page.user_id.is_empty() {
        i18n::display("view.instance_history.label.self")
    } else if page.user_name.is_empty() {
        i18n::display("view.instance_history.label.selected_user")
    } else {
        page.user_name.clone()
    };
    let trigger = Button::new(label)
        .icon(&icons::USER_ROUND)
        .variant(ButtonVariant::Neutral)
        .on_press_tx(|s: &mut State, tx| {
            s.ui.toggle("visited-people");
            s.features.worlds.visited.people_query = TextEdit::default();
            tx.focus("visited-people-query", false);
            people::load(s);
        })
        .build(k)
        .key("visited-people-button");
    if !s.ui.is_open("visited-people") {
        return trigger;
    }
    let hint = i18n::display("view.instance_history.placeholder.user");
    let query = TextInput::new(&page.people_query)
        .placeholder(hint.clone())
        .label(hint)
        .leading_icon(&icons::SEARCH)
        .width(Some(280.0))
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.worlds.visited.people_query })
        .build(k)
        .key("visited-people-query");
    let found = std::rc::Rc::new(people::matching(s));
    let keys = std::rc::Rc::clone(&found);
    let results = if found.is_empty() {
        text(i18n::display("empty_state.search_no_results"))
            .font(k.ty.small)
            .color(k.c.text_muted)
            .padding(8.0)
    } else {
        ui::rows(
            "visited-people-list",
            found.len(),
            32.0,
            move |_, at| keys.get(at).map_or("", |(id, _)| id.as_str()).to_owned().into(),
            move |s, at| {
                let k = ui::kit(s);
                let Some((id, name)) = found.get(at).cloned() else { return rune::el() };
                let chosen = s.features.worlds.visited.target(s.store.me()) == id;
                let title = name.clone();
                row()
                    .key(format!("visited-person-{id}"))
                    .role("button")
                    .label(title.clone())
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .items_center()
                    .radius(6.0)
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, _tx| set_target(s, &id, &title))
                    .child(
                        text(name)
                            .font(if chosen { k.ty.ui_medium } else { k.ty.ui })
                            .color(if chosen { k.c.text_accent } else { k.c.text_base })
                            .truncate(),
                    )
            },
        )
        .h(260.0)
    };
    Popover::new("visited-people")
        .label(i18n::display("view.instance_history.placeholder.user"))
        .trigger(trigger)
        .open(true)
        .padding(8.0)
        .child(col().w(280.0).gap(6.0).child(query).child(results))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

fn sort_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.visited;
    let label = i18n::display("dialog.previous_instances.label.sort_by");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(|s: &mut State| s.ui.toggle("visited-sort"))
        .build(k)
        .key("visited-sort-button");
    let mut menu = Menu::new("visited-sort")
        .trigger(trigger)
        .open(s.ui.is_open("visited-sort"))
        .on_close(|s: &mut State| s.ui.open = None)
        .group_label(label);
    for (sort, key) in [
        (Sort::Date, "table.previous_instances.date"),
        (Sort::Location, "dialog.previous_instances.label.location"),
        (Sort::Duration, "table.previous_instances.time"),
    ] {
        menu = menu.item(
            MenuItem::new(i18n::display(key))
                .checked(page.sort == sort)
                .on_select(move |s: &mut State| s.features.worlds.visited.sort = sort),
        );
    }
    menu.separator()
        .item(
            MenuItem::new(i18n::display("dialog.previous_instances.label.sort_descending"))
                .checked(!page.ascending)
                .on_select(|s: &mut State| {
                    let page = &mut s.features.worlds.visited;
                    page.ascending = !page.ascending;
                }),
        )
        .build(k, layer)
}

fn dates_button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.visited;
    let title = i18n::display("view.instance_history.label.date_range");
    let label = if page.user_chose_range() { page.range.label() } else { title.clone() };
    let trigger = IconButton::new(&icons::CALENDAR)
        .variant(if page.user_chose_range() {
            IconButtonVariant::Ghost
        } else {
            IconButtonVariant::GhostMuted
        })
        .label(label.clone())
        .help(label)
        .on_press_tx(|s: &mut State, tx| {
            focus_calendar(tx, "visited-dates");
            s.ui.toggle("visited-dates");
            s.features.worlds.visited.picker = dates::picker(s, s.features.worlds.visited.range);
        })
        .build(k)
        .key("visited-dates-button");
    popover(s, k, layer, "visited-dates", title, trigger, || {
        panel(
            k,
            "visited-dates",
            &page.picker,
            dates::options(s),
            |s| &mut s.features.worlds.visited.picker,
            |s, _tx| super::clear_range(s),
            |s, chosen, tx| set_range(s, dates::range_of(chosen), tx),
        )
    })
}

fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.visited;
    let mut items = vec![picker(s, k, layer)];
    for (day_mode, name, label) in [
        (false, "search", i18n::t("ui.worlds.all_visits", "All visits")),
        (true, "day", i18n::display("view.instance_history.mode.day")),
    ] {
        items.push(ui::chip(
            k,
            &format!("visited-mode-{name}"),
            &label,
            page.day_mode == day_mode,
            move |s: &mut State, _tx| set_mode(s, day_mode),
        ));
    }
    if page.day_mode {
        items.push(day_view::controls(s, k, layer));
        items.push(spacer());
    } else {
        items.push(spacer());
        let hint = i18n::display("dialog.previous_instances.search_placeholder");
        let hint_width = hint.chars().count() as f32 * 6.5 + 48.0;
        let search = TextInput::new(&page.search)
                .placeholder(hint.clone())
                .label(hint)
                .leading_icon(&icons::SEARCH)
                .clear_when_filled(&page.search.text)
                .width(None)
                .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.worlds.visited.search })
                .build(k)
                .key("visited-search");
        let tools = [dates_button(s, k, layer), sort_menu(s, k, layer)];
        // A line of its own on a phone, where the chips leave it no room.
        if ui::phone() {
            items.extend(tools);
            items.push(search.w_full());
        } else {
            items.push(ui::search_box(search, hint_width.max(200.0)));
            items.extend(tools);
        }
    }
    ui::filter_bar(items)
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = &s.features.worlds.visited;
    let bar = bar(s, k, layer);
    // The list has the whole page until there is a visit to show beside it.
    let split = page.width >= SPLIT && page.details.is_some();
    let detail = page.details.is_some().then(|| visit::build(s, k, layer, PLACE));
    // The list is the same element either way, so opening a visit does not move it.
    let list = |width: f32| list::build(s, k, width).key("visited-side");
    let (list, beside, over) = if split {
        (list(list_width(page.width)).w(list_width(page.width)), detail, None)
    } else {
        (list(page.width).grow(1.0).w(0.0), None, detail)
    };
    let beside = beside.map(|detail| detail.key("visited-detail").grow(1.0).w(0.0));
    let body = ui::stacked("visited-body", row().items_stretch().child(list).children(beside), over);
    let mut content = col().w_full().h_full().min_h(0.0);
    if page.day_mode {
        content = content.child(day_view::chart(s, k, layer).key("visited-chart"));
    }
    content = content.child(body.w_full().grow(1.0).min_h(0.0));
    content = content.children(super::row_menu::build(s, k, layer));
    let content = content.on_layout_tx(|s: &mut State, rect, _tx: &mut Tx| {
        s.features.worlds.visited.width = rect[2];
    });
    ui::page("visited", Some(bar), content)
}
