//! The dialog listing past instances.

use rune::{col, el, row, text, El, PointerPress, Tx};
use rune_kit::{Dialog, IconButton, Kit, MenuItem, TextInput, context_menu};

use crate::i18n;
use crate::location::{display_location, parse_location};
use crate::state::State;
use crate::ui::{self, icons};

use super::history::{self, History};
use super::history_model::{self as model, Sort};
use crate::features::worlds::visit;

const HEIGHT: f32 = 440.0;
/// One visit in the list.
const LINE: f32 = 48.0;

/// The height of the list: what every visit needs, so that a search does not move the dialog.
fn list_height(history: &History) -> f32 {
    (history.visits.len() as f32 * LINE).clamp(LINE * 4.0, HEIGHT - 80.0)
}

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
    if s.features.invites.launch.is_some()
        || s.features.invites.invite.is_some()
        || visit::dialogs::open(s)
    {
        return;
    }
    if history.details.is_some() {
        let panel = visit::build(s, k, layer, history::PLACE);
        // As tall as its people need. The panel has a margin of its own.
        let people = history.details.as_ref().map_or(0, |details| details.players.len());
        let tall = (people as f32 * 30.0 + 200.0).clamp(320.0, 540.0);
        let body = col().w_full().shrink().min_h(0.0).h(tall).pb(8.0).child(panel);
        Dialog::new("history-details", i18n::display("dialog.previous_instances.info"))
            .open(true)
            .fit()
            .width(760.0)
            .child(body)
            .on_close(close)
            .build(k, layer);
        return;
    }
    let count = history.visits.len();
    let description = i18n::display_with(
        "dialog.previous_instances.label.recorded_instance_visits_count",
        &[("count", &count.to_string())],
    );
    // A menu at a point of the window belongs over the dialog, so it comes after it.
    let mut over = Vec::new();
    let body = match ui::loading(k, &history.load, |s: &mut State, _tx| history::load(s)) {
        Some(waiting) => col().w_full().h(HEIGHT).child(waiting),
        None => table(s, k, &mut over, history),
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
    layer.extend(over);
}

fn header(k: &Kit, history: &History, key: Sort, label: &str, id: &str) -> El {
    let label = i18n::display(label);
    let sorted = history.sort == key;
    let arrow = if history.descending { &icons::ARROW_DOWN } else { &icons::ARROW_UP };
    row()
        .key(id.to_owned())
        .role("button")
        .label(label.clone())
        .h(28.0)
        .px(6.0)
        .mx(-6.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            if let Some(history) = s.features.invites.history.as_mut() {
                (history.sort, history.descending) =
                    next_sort(history.sort, history.descending, key);
            }
        })
        .child(text(label).font(k.ty.small_medium).color(if sorted { k.c.text_base } else { k.c.text_muted }))
        .children(sorted.then(|| rune::icon(arrow, 12.0).color(k.c.icon_base)))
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
        .width(None)
        .build(k)
        .key("history-search");
    // Laid out like a line below, so each heading stands over its column. A phone's lines have
    // the place first and the date under it.
    let phone = ui::phone();
    let middle = row()
        .grow(1.0)
        .w(0.0)
        .gap(16.0)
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
        ));
    let date = header(k, history, Sort::Date, "table.previous_instances.date", "history-date");
    let time = header(k, history, Sort::Duration, "table.previous_instances.time", "history-time");
    let sorts = row().w_full().px(16.0).gap(12.0).items_center();
    let sorts = if phone {
        sorts.gap(16.0).child(date).child(middle).child(time)
    } else {
        // The dots of a line stand after its length.
        sorts.child(row().w(112.0).child(date)).child(middle).child(time).child(el().w(28.0))
    };
    let body = if shown.is_empty() {
        let detail = if history.query.text.trim().is_empty() {
            String::new()
        } else {
            i18n::display("empty_state.search_no_results")
        };
        col().w_full().h(list_height(history)).child(ui::empty(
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
            LINE,
            move |_s: &State, at| format!("visit-{}", rows[at]).into(),
            move |s: &State, at| line(s, &kit, shown[at]),
        );
        col().w_full().h(list_height(history)).child(list).children(menu)
    };
    col().w_full().gap(8.0).child(search).child(sorts).child(body)
}

fn open_menu(s: &mut State, index: usize, location: &str, at: PointerPress) {
    visit::actions::ensure(s, location);
    if let Some(history) = s.features.invites.history.as_mut() {
        history.menu_at = Some(at);
        s.ui.open = Some(format!("history-more-{index}"));
    }
}

fn menu(s: &State, k: &Kit, layer: &mut Vec<El>, history: &History, index: usize) -> El {
    let location = history.visits[index].location.clone();
    let empty = location.is_empty();
    let copied = location.clone();
    let joined = location;
    let key = format!("history-more-{index}");
    let anchor = el().key("history-menu-anchor").size(0.0, 0.0);
    let mut menu = context_menu(key, anchor, history.menu_at)
        .on_close(|s: &mut State| s.ui.open = None)
        .item(
            MenuItem::new(i18n::display("component.instance_action_bar.join"))
                .icon(&icons::ROCKET)
                .disabled(empty)
                .on_select_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    super::launch(s, &joined, tx);
                }),
        )
        .item(
            MenuItem::new(i18n::display("dialog.previous_instances.action.copy_instance_id"))
                .icon(&icons::COPY)
                .disabled(empty)
                .on_select_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    tx.copy(copied.clone());
                    s.ui.toasts.success(i18n::display(
                        "dialog.previous_instances.success.instance_id_copied",
                    ));
                }),
        )
        .separator();
    for item in visit::actions::items(s, &history.visits[index].location) {
        menu = menu.item(item);
    }
    menu.separator()
        .item(
            MenuItem::new(i18n::display("common.actions.delete"))
                .icon(&icons::TRASH2)
                .danger(true)
                .disabled(empty)
                .on_select_tx(move |s: &mut State, _tx: &mut Tx| {
                    s.ui.open = None;
                    history::delete(s, index);
                }),
        )
        .build(k, layer)
}

/// World, room number, access type and group: with the region's flag, what tells one record from
/// another, even in a single world's history.
fn room_line(location: &str, world: &str, group: &str) -> String {
    let parsed = parse_location(location);
    let mut name = if world.is_empty() { parsed.world_id.clone() } else { world.to_owned() };
    if !parsed.instance_name.is_empty() {
        name = format!("{name} #{}", parsed.instance_name);
    }
    display_location(location, &name, group)
}

fn line(s: &State, k: &Kit, index: usize) -> El {
    let Some(history) = &s.features.invites.history else { return col() };
    let Some(visit) = history.visits.get(index) else { return col() };
    let place = room_line(&visit.location, &visit.world_name, &visit.group_name);
    let creator = history.owner_name(s, visit);
    let (room, clicked) = (visit.location.clone(), visit.location.clone());
    let label = i18n::display("dialog.previous_instances.action.more_actions");
    let phone = ui::phone();
    let at = visit::written(model::ms(&visit.created_at), crate::i18n::moment::recent);
    let under = match (phone, creator.trim()) {
        (true, "" | "\u{2014}") => at.clone(),
        (true, creator) => format!("{at} \u{b7} {creator}"),
        (false, "\u{2014}") => String::new(),
        (false, creator) => creator.to_owned(),
    };
    let when = (!phone).then(|| text(at).font(k.ty.small).color(k.c.text_muted).w(112.0));
    row()
        .key(format!("visit-{index}"))
        .role("button")
        .label(i18n::display("dialog.previous_instances.description.open_instance_details"))
        .w_full()
        .h(LINE)
        .px(8.0)
        .gap(12.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| history::show_details(s, index))
        .children(when)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .children(crate::ui::location_flag(k, &visit.location))
                        .child(text(place).font(k.ty.ui).color(k.c.text_base).truncate().shrink().min_w(0.0)),
                )
                .children((!under.is_empty()).then(|| text(under).font(k.ty.small).color(k.c.text_muted).truncate())),
        )
        .child(text(visit::length(visit.time)).font(k.ty.small).color(k.c.text_muted))
        .child(
            IconButton::new(&icons::ELLIPSIS)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(label)
                .on_press_tx(move |s: &mut State, tx| {
                    let at = tx.press_point().map_or(PointerPress { x: 240.0, y: 160.0 }, |point| point.window());
                    open_menu(s, index, &room, at);
                })
                .build(k)
                .key(format!("history-more-button-{index}")),
        )
        .on_secondary_press(move |s: &mut State, at, _| open_menu(s, index, &clicked, at))
}
