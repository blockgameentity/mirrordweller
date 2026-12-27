//! Columns: several filtered lists side by side.

use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};

use crate::ui::ScrollList as _;
use super::super::control;
use super::super::kind::{self, Kind};
use super::super::names;
use super::super::row::Row;
use super::super::time;
use super::column_menu::{GAP, grip, open_manager, pane_menu};
use super::{list, menus, now_ms, summary};
use crate::feedcolumns::{Column, Density};
use crate::feedtime::GroupSelection;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;
use crate::{i18n, shell};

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
        i18n::display("dialog.purchase_history.all_types")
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
    let mut panes = row().key("feed-columns").h_full().gap(GAP).px(12.0).pb(8.0);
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
    let title = column.shown_title();
    let head = row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .child(grip(k, &id, index))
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

/// Why a column shows nothing, within its width.
fn blank_block(
    width: f32,
    k: &Kit,
    picture: &'static rune::Icon,
    title: &str,
    detail: &str,
    action: Option<El>,
) -> El {
    let line = |value: &str| text(value.to_owned()).w_full().wrap_anywhere();
    col()
        .w(width)
        .items_center()
        .gap(6.0)
        .child(rune::icon(picture, 24.0).color(k.c.icon_faint))
        .child(line(title).font(k.ty.ui_medium).color(k.c.text_base))
        .child(line(detail).font(k.ty.small).color(k.c.text_muted))
        .children(action)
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
                    .variant(ButtonVariant::Neutral)
                    .on_press(move |s: &mut State| open_manager(s, Some(edited.clone())))
                    .build(k)
                    .key(format!("feed-column-configure-{id}"));
                blank_block(
                    column.width as f32 - 24.0,
                    k,
                    &icons::RSS,
                    &i18n::display("view.feed.columns.empty_title"),
                    &i18n::display("view.feed.columns.empty_description"),
                    Some(configure),
                )
            }
            Load::Failed(error) => blank_block(
                column.width as f32 - 24.0,
                k,
                &icons::CIRCLE_ALERT,
                &i18n::display("view.feed.error.feed_query_failed"),
                error,
                Some(
                    Button::new(i18n::display("common.action.retry"))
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
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            density.row_height,
            move |s: &State, index| {
                control::stream(s, Some(&keyed))
                    .and_then(|stream| stream.rows.get(index))
                    .map_or_else(|| "foot".to_owned(), Row::id)
                    .into()
            },
            crate::ui::roomed(move |s: &State, index| {
                let Some(stream) = control::stream(s, Some(&built)) else { return el() };
                match stream.rows.get(index) {
                    Some(item) => line(s, &kit, item, &built, many),
                    None if stream.loading_older => {
                        row().w_full().center().py(8.0).child(Spinner::new().build(&kit))
                    }
                    None => el().h(8.0),
                }
            }),
        )
        .virtual_rows_version((crate::i18n::moment::style(), stream.revision, s.features.feed.tick, s.store.closed.revision))
        .on_visible_rows(move |s: &mut State, range| {
            control::seen(s, Some(&watched), &range, count)
        })
        .growth(rune::GrowthSpec::default());
    holder.child(
        col()
            .key(format!("feed-column-scroll-{id}"))
            .w_full()
            .h_full()
            .scroll_list(&format!("feed-column-scroll-{id}"))
            .child(rows),
    )
}

fn line(s: &State, k: &Kit, item: &Row, column: &str, many: bool) -> El {
    let prefs = &s.features.feed.prefs;
    let density = if prefs.dense { Density::Dense } else { Density::Compact }.config();
    let id = item.id();
    let name = names::of(s, item);
    let when = time::beside(item.at_ms, now_ms(), prefs);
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
        .child(two_lines(s, k, item, column, many, when));
    if s.features.feed.fresh.contains(&id) {
        out = out.fill(k.c.surface_raised);
    }
    out
}

/// Who and when, and under it what happened: an entry where a sentence has no room. `when` is
/// the time to show and the one to say on hover.
pub(super) fn two_lines(s: &State, k: &Kit, item: &Row, column: &str, many: bool, when: (String, String)) -> El {
    let (id, name, (when, exact)) = (item.id(), names::of(s, item), when);
    let (user, title) = (item.user_id.clone(), name.clone());
    let who = text(name.clone())
                .key(format!("feed-{column}-who-{id}"))
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate()
                .role("button")
                .label(name.clone())
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| {
                    super::super::actions::open_person(s, &user, &title, tx);
                });
    let top = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(shell::person_hover(who, format!("feed-{column}-who-{id}"), &item.user_id))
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
    col().grow(1.0).w(0.0).gap(2.0).child(top).child(bottom)
}

