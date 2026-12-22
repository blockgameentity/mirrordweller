//! Columns: several filtered lists side by side.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Menu, MenuItem, Spinner};

use super::super::control;
use super::super::kind::{self, Kind};
use super::super::names;
use super::super::prefs;
use super::super::row::Row;
use super::super::time;
use super::manager::Draft;
use super::{list, menus, now_ms, summary};
use crate::feedcolumns::{Column, Density};
use crate::feedtime::GroupSelection;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;
use crate::{i18n, ui};

/// Who a column shows, who it leaves out, and which types.
pub fn describe(column: &Column) -> (String, Option<String>, String) {
    let scope = &column.config.friend_scope;
    let count = |key: &str, count: usize| i18n::display_with(key, &[("count", &count.to_string())]);
    let who = if scope.kind != "favorites" {
        i18n::display("view.feed.columns.all_friends")
    } else {
        match &scope.group_keys {
            Some(GroupSelection::Groups(keys)) => {
                count("view.feed.columns.groups_count", keys.len())
            }
            _ => i18n::display("view.feed.columns.all_favorites"),
        }
    };
    let without = match &scope.excluded_favorite_group_keys {
        Some(GroupSelection::All) => {
            Some(i18n::display("view.feed.columns.except_all_favorites"))
        }
        Some(GroupSelection::Groups(keys)) if !keys.is_empty() => {
            Some(count("view.feed.columns.except_groups_count", keys.len()))
        }
        _ => None,
    };
    let kinds =
        kind::normalize(column.config.feed_types.iter().filter_map(|value| Kind::parse(value)));
    let types = if kinds.is_empty() {
        i18n::t("ui.feed.all_types", "All types")
    } else {
        let mut shown: Vec<String> = kinds.iter().take(3).map(|kind| kind.label()).collect();
        if kinds.len() > 3 {
            shown.push(format!("+{}", kinds.len() - 3));
        }
        shown.join(", ")
    };
    (who, without, types)
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let columns = &s.features.feed.prefs.columns;
    let mut panes = row().key("feed-columns").h_full().gap(10.0).px(12.0).pb(8.0);
    for (index, column) in columns.iter().enumerate() {
        panes = panes.child(pane(s, k, layer, column, index));
    }
    col()
        .key("feed-columns-scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll_x()
        .child(panes)
}

fn pane(s: &State, k: &Kit, layer: &mut Vec<El>, column: &Column, index: usize) -> El {
    let id = column.id.clone();
    let (who, without, types) = describe(column);
    let mut about = who;
    if let Some(without) = without {
        about = format!("{about} · {without}");
    }
    about = format!("{about} · {types}");
    let title = column.title.clone();
    let head = row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(about).font(k.ty.small).color(k.c.text_faint).truncate()),
        )
        .child(pane_menu(s, k, layer, column, index));
    let body = body(s, k, column);
    let stream = control::stream(s, Some(&id));
    let pill = stream.and_then(|stream| {
        list::latest_pill(k, stream, Some(id.clone()), format!("feed-column-scroll-{id}"))
    });
    col()
        .key(format!("feed-column-{id}"))
        .w(column.width as f32)
        .h_full()
        .min_h(0.0)
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .child(head)
        .children(pill)
        .child(body)
}

fn open_manager(s: &mut State, selected: Option<String>) {
    let columns = s.features.feed.prefs.columns.clone();
    s.features.feed.manager = Some(Draft::new(columns, selected));
    s.ui.open = None;
}

fn move_column(s: &mut State, index: usize, forward: bool) {
    let mut columns = s.features.feed.prefs.columns.clone();
    let other = if forward { index + 1 } else { index.wrapping_sub(1) };
    if index < columns.len() && other < columns.len() {
        columns.swap(index, other);
        // Only the order changes, so the loaded lists stay.
        s.features.feed.prefs.columns = columns;
        prefs::save_columns(s);
    }
}

fn pane_menu(s: &State, k: &Kit, layer: &mut Vec<El>, column: &Column, index: usize) -> El {
    let id = column.id.clone();
    let key = format!("feed-column-menu-{id}");
    let toggle = key.clone();
    let label = i18n::display("nav_tooltip.more");
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .label(label.clone())
        .help(label)
        .on_press(move |s: &mut State| s.ui.toggle(&toggle))
        .build(k)
        .key(format!("feed-column-more-{id}"));
    let count = s.features.feed.prefs.columns.len();
    let configured = id.clone();
    Menu::new(key.clone())
        .trigger(trigger)
        .open(s.ui.is_open(&key))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(
            MenuItem::new(i18n::display("view.feed.columns.manage"))
                .icon(&icons::SETTINGS)
                .on_select_tx(move |s: &mut State, _| open_manager(s, Some(configured.clone()))),
        )
        .item(
            MenuItem::new(i18n::display("table.action.move_column_left"))
                .icon(&icons::ARROW_LEFT)
                .disabled(index == 0)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    move_column(s, index, false);
                }),
        )
        .item(
            MenuItem::new(i18n::display("table.action.move_column_right"))
                .icon(&icons::ARROW_RIGHT)
                .disabled(index + 1 >= count)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    move_column(s, index, true);
                }),
        )
        .separator()
        .item(
            MenuItem::new(i18n::display("common.actions.delete"))
                .icon(&icons::TRASH2)
                .danger(true)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    delete(s, &id);
                }),
        )
        .build(k, layer)
}

/// Removes a column; the last one can only give way to the presets.
fn delete(s: &mut State, id: &str) {
    let mut columns = s.features.feed.prefs.columns.clone();
    if columns.len() > 1 {
        columns.retain(|column| column.id != id);
        control::set_columns(s, columns);
    } else {
        s.ui.confirm = Some(crate::ui::Confirm::new(
            i18n::display("view.feed.columns.restore_preset_title"),
            i18n::display("view.feed.columns.restore_preset_description"),
            i18n::display("view.feed.columns.restore_preset_confirm"),
            |s, _| control::set_columns(s, crate::feedcolumns::default_config()),
        ));
    }
}

fn body(s: &State, k: &Kit, column: &Column) -> El {
    let id = column.id.clone();
    let holder = col().w_full().grow(1.0).h(0.0);
    let Some(stream) = control::stream(s, Some(&id)) else { return holder };
    if control::waits_for_favorites(s, Some(column)) {
        return holder.center().child(Spinner::new().build(k));
    }
    if stream.rows.is_empty() {
        let blank = match &stream.load {
            Load::Ready => {
                let edited = id.clone();
                let configure = Button::new(i18n::display("view.feed.columns.manage"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut State| open_manager(s, Some(edited.clone())))
                    .build(k)
                    .key(format!("feed-column-configure-{id}"));
                ui::empty(
                    k,
                    &icons::RSS,
                    &i18n::display("view.feed.columns.empty_title"),
                    &i18n::display("view.feed.columns.empty_description"),
                    Some(configure),
                )
            }
            Load::Failed(error) => ui::empty(
                k,
                &icons::CIRCLE_ALERT,
                &i18n::display("view.feed.error.feed_query_failed"),
                error,
                Some(
                    Button::new(i18n::display("common.actions.retry"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(control::reload)
                        .build(k)
                        .key(format!("feed-column-retry-{id}")),
                ),
            ),
            _ => Spinner::new().build(k),
        };
        return holder.center().px(10.0).child(blank);
    }
    let density = if s.features.feed.prefs.dense { Density::Dense } else { Density::Compact }.config();
    let count = stream.rows.len() + 1;
    let (keyed, built, watched) = (id.clone(), id.clone(), id.clone());
    let kit = k.clone();
    let many = column.config.feed_types.len() > 1;
    let rows = col()
        .key(format!("feed-column-rows-{id}"))
        .w_full()
        .px(4.0)
        .virtual_rows(
            count,
            density.row_height,
            move |s: &State, index| {
                control::stream(s, Some(&keyed))
                    .and_then(|stream| stream.rows.get(index))
                    .map_or_else(|| "foot".to_owned(), Row::id)
                    .into()
            },
            move |s: &State, index| {
                let Some(stream) = control::stream(s, Some(&built)) else { return el() };
                match stream.rows.get(index) {
                    Some(item) => line(s, &kit, item, &built, many),
                    None if stream.loading_older => {
                        row().w_full().center().py(8.0).child(Spinner::new().build(&kit))
                    }
                    None => el().h(8.0),
                }
            },
        )
        .virtual_rows_version(stream.revision ^ (s.features.feed.tick << 32))
        .on_visible_rows(move |s: &mut State, range| {
            control::seen(s, Some(&watched), &range, count)
        })
        .growth(rune::GrowthSpec::default());
    holder.child(
        col()
            .key(format!("feed-column-scroll-{id}"))
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .child(rows),
    )
}

fn line(s: &State, k: &Kit, item: &Row, column: &str, many: bool) -> El {
    let prefs = &s.features.feed.prefs;
    let density = if prefs.dense { Density::Dense } else { Density::Compact }.config();
    let id = item.id();
    let name = names::of(s, item);
    let (when, exact) = time::beside(item.at_ms, now_ms(), prefs);
    let (user, title) = (item.user_id.clone(), name.clone());
    let top = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            text(name.clone())
                .key(format!("feed-{column}-who-{id}"))
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate()
                .role("button")
                .label(name.clone())
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| {
                    super::super::actions::open_person(s, &user, &title, tx);
                }),
        )
        .child(rune::spacer())
        .child(
            text(when)
                .key(format!("feed-{column}-time-{id}"))
                .font(k.ty.small)
                .color(k.c.text_faint)
                .help(exact),
        );
    let kind_label = item.kind.map(|kind| kind.label()).unwrap_or_default();
    let bottom = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(rune::icon(summary::kind_icon(item.kind), 12.0).color(k.c.icon_faint))
        .children(many.then(|| text(kind_label).font(k.ty.small).color(k.c.text_faint)))
        .child(summary::build(s, k, item, column).grow(1.0).w(0.0));
    let (menu_column, menu_row) = (column.to_owned(), id.clone());
    let mut out = row()
        .key(format!("feed-{column}-row-{id}"))
        .label(name.clone())
        .w_full()
        .h(density.row_height)
        .px(6.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_secondary_press(move |s: &mut State, at, _| {
            menus::open_at(s, Some(&menu_column), &menu_row, at);
        })
        .children(
            density
                .show_avatar
                .then(|| list::face(s, k, &item.user_id, &name, density.avatar_size)),
        )
        .child(col().grow(1.0).w(0.0).gap(2.0).child(top).child(bottom));
    if s.features.feed.fresh.contains(&id) {
        out = out.fill(k.c.surface_raised);
    }
    out
}

/// Density and the column manager.
pub fn options(s: &State, mut menu: Menu) -> Menu {
    let dense = s.features.feed.prefs.dense;
    menu = menu.group_label(i18n::display("view.feed.columns.density"));
    for (value, key) in crate::feedcolumns::DENSITY_OPTIONS {
        let chosen = value == "dense";
        menu = menu.item(MenuItem::new(i18n::display(key)).checked(chosen == dense).on_select_tx(
            move |s: &mut State, _| {
                s.ui.open = None;
                s.features.feed.prefs.dense = chosen;
                prefs::save_density(s);
            },
        ));
    }
    menu.separator().item(
        MenuItem::new(i18n::display("view.feed.columns.manage_list"))
            .icon(&icons::SETTINGS)
            .on_select_tx(|s: &mut State, _| open_manager(s, None)),
    )
}

