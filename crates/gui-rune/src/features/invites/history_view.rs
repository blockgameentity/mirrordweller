//! The dialog listing past instances.

use rune::{col, row, spacer, text, El, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, Kit, Menu, MenuItem, TextInput};

use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

use super::history::{self, History};
use super::history_model::{self as model, Sort};
use super::history_details;

const HEIGHT: f32 = 440.0;

fn close(s: &mut State) {
    s.features.invites.history = None;
}

/// The next sort after a press on `key`: descending or ascending, then none.
pub(super) fn next_sort(sort: Sort, descending: bool, key: Sort) -> (Sort, bool) {
    if sort != key {
        (key, key == Sort::Date)
    } else if descending {
        (sort, false)
    } else if key == Sort::Date {
        (Sort::None, true)
    } else {
        (sort, true)
    }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(history) = &s.features.invites.history else { return };
    // These take its place until they close.
    if s.features.invites.launch.is_some() || s.features.invites.invite.is_some() {
        return;
    }
    if let Some(details) = &history.details {
        let body = history_details::build(s, k, layer, history, details);
        Dialog::new("history-details", i18n::display("dialog.previous_instances.info"))
            .open(true)
            .fit()
            .width(760.0)
            .child(super::dialog_body(body))
            .on_close(close)
            .build(k, layer);
        return;
    }
    let count = history.visits.len();
    let description = i18n::display("dialog.previous_instances.label.recorded_instance_visits_count")
        .replace("{count}", &count.to_string());
    let body = match ui::loading(k, &history.load, |s: &mut State, _tx| history::load(s)) {
        Some(waiting) => col().w_full().h(HEIGHT).child(waiting),
        None => table(s, k, layer, history),
    };
    let title = if history.title.is_empty() {
        i18n::display("dialog.previous_instances.info")
    } else {
        history.title.clone()
    };
    Dialog::new("history", title)
        .open(true)
        .fit()
        .width(760.0)
        .description(description)
        .child(super::dialog_body(body))
        .on_close(close)
        .build(k, layer);
}

fn header(k: &Kit, history: &History, key: Sort, label: &str, id: &str) -> El {
    let button = Button::new(i18n::display(label))
        .variant(ButtonVariant::Ghost)
        .on_press(move |s: &mut State| {
            if let Some(history) = s.features.invites.history.as_mut() {
                (history.sort, history.descending) =
                    next_sort(history.sort, history.descending, key);
            }
        });
    let button = if history.sort == key {
        button.icon(if history.descending { &icons::ARROW_DOWN } else { &icons::ARROW_UP })
    } else {
        button
    };
    button.build(k).key(id.to_owned())
}

fn table(s: &State, k: &Kit, layer: &mut Vec<El>, history: &History) -> El {
    let shown = model::shown(
        &history.visits,
        &history.query.text,
        history.sort,
        history.descending,
        |visit| history.owner_name(s, visit),
    );
    let search = TextInput::new(&history.query)
        .label(i18n::display("dialog.previous_instances.search_placeholder"))
        .placeholder(i18n::display("dialog.previous_instances.search_placeholder"))
        .leading_icon(&icons::SEARCH)
        .on_edit(|s: &mut State| match s.features.invites.history.as_mut() {
            Some(history) => &mut history.query,
            None => &mut s.side_panel_filter,
        })
        .build(k)
        .key("history-search");
    let sorts = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(header(k, history, Sort::Date, "table.previous_instances.date", "history-date"))
        .child(header(
            k,
            history,
            Sort::Location,
            "dialog.previous_instances.label.location",
            "history-location",
        ))
        .child(header(
            k,
            history,
            Sort::Creator,
            "table.previous_instances.instance_creator",
            "history-creator",
        ))
        .child(header(k, history, Sort::Duration, "table.previous_instances.time", "history-time"))
        .child(spacer())
        .child(
            text(format!("{}/{}", shown.len(), history.visits.len()))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    let body = if shown.is_empty() {
        let detail = if history.query.text.trim().is_empty() {
            String::new()
        } else {
            i18n::display("empty_state.search_no_results")
        };
        col().w_full().h(HEIGHT - 80.0).child(ui::empty(
            k,
            &icons::HISTORY,
            &i18n::display("dialog.previous_instances.empty.no_instance_records"),
            &detail,
            None,
        ))
    } else {
        // Only one menu is open at a time, so it is built here, over the list.
        let open = shown.iter().copied().find(|i| s.ui.is_open(&format!("history-more-{i}")));
        let menu = open.map(|i| menu(s, k, layer, history, i));
        let rows = shown.clone();
        let kit = k.clone();
        let list = ui::rows(
            "history-list",
            shown.len(),
            48.0,
            move |_s: &State, at| format!("visit-{}", rows[at]).into(),
            move |s: &State, at| line(s, &kit, shown[at]),
        );
        col().w_full().h(HEIGHT - 80.0).child(list).children(menu)
    };
    col().w_full().gap(8.0).child(search).child(sorts).child(body)
}

fn menu(s: &State, k: &Kit, layer: &mut Vec<El>, history: &History, index: usize) -> El {
    let location = history.visits[index].location.clone();
    let empty = location.is_empty();
    let copied = location.clone();
    let joined = location;
    let key = format!("history-more-{index}");
    Menu::new(key.clone())
        .trigger(col())
        .open(s.ui.is_open(&key))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(
            MenuItem::new(i18n::display("dialog.launch.header"))
                .disabled(empty)
                .on_select_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    super::launch(s, &joined, tx);
                }),
        )
        .item(
            MenuItem::new(i18n::display("dialog.previous_instances.action.copy_instance_id"))
                .disabled(empty)
                .on_select_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    tx.copy(copied.clone());
                    s.ui.toasts.success(i18n::display(
                        "dialog.previous_instances.success.instance_id_copied",
                    ));
                }),
        )
        .separator()
        .item(
            MenuItem::new(i18n::display("common.actions.delete"))
                .disabled(empty)
                .on_select_tx(move |s: &mut State, _tx: &mut Tx| {
                    s.ui.open = None;
                    history::delete(s, index);
                }),
        )
        .build(k, layer)
}

fn line(s: &State, k: &Kit, index: usize) -> El {
    let Some(history) = &s.features.invites.history else { return col() };
    let Some(visit) = history.visits.get(index) else { return col() };
    let place = if visit.world_name.is_empty() {
        visit.location.clone()
    } else {
        visit.world_name.clone()
    };
    let group = if visit.group_name.is_empty() {
        String::new()
    } else {
        format!(" \u{b7} {}", visit.group_name)
    };
    let creator = history.owner_name(s, visit);
    let toggle = format!("history-more-{index}");
    let label = i18n::display("dialog.previous_instances.action.more_actions");
    row()
        .key(format!("visit-{index}"))
        .role("button")
        .label(i18n::display("dialog.previous_instances.description.open_instance_details"))
        .w_full()
        .h(48.0)
        .px(8.0)
        .gap(12.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| history::show_details(s, index))
        .child(
            text(model::stamp(model::ms(&visit.created_at), "%Y-%m-%d %H:%M"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .w(112.0),
        )
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(
                    text(format!("{place}{group}")).font(k.ty.ui).color(k.c.text_base).truncate(),
                )
                .child(text(creator).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .child(text(model::length(visit.time)).font(k.ty.small).color(k.c.text_muted))
        .child(
            IconButton::new(&icons::ELLIPSIS)
                .label(label.clone())
                .help(label)
                .on_press(move |s: &mut State| s.ui.toggle(&toggle))
                .build(k)
                .key(format!("history-more-button-{index}")),
        )
}
