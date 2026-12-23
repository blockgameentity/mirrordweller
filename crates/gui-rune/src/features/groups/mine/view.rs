//! The My groups page: sections, the edit mode and what can be done to many
//! groups at once.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, col, row, spacer, text};
use rune_kit::{ButtonVariant, Kit};

use super::{GroupRow, Kind, Section, Sort, actions, load, rows};
use crate::features::groups::widgets::{button, counted, header, icon_button, menu, note, search, select};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

/// One line of the list.
#[derive(Clone)]
pub enum Line {
    Header(Section, usize),
    Group(GroupRow, Option<usize>),
    Pending(GroupRow, Kind),
    /// Shows the rest of a long list of invitations, or folds it again.
    MorePending(usize),
}

/// Invitations shown before the rest are asked for, so your groups stay in
/// sight: one line of them, or three where a line holds fewer.
const FIRST_PENDING: usize = 3;

const COLUMN: f32 = 460.0;

fn first_pending(s: &State) -> usize {
    ui::flow::across(crate::shell::page_width(s) - 16.0, COLUMN).max(FIRST_PENDING)
}

impl Line {
    fn key(&self) -> String {
        match self {
            Line::Header(section, _) => format!("section-{section:?}"),
            Line::Group(group, _) => format!("group-{}", group.id),
            Line::Pending(group, kind) => format!("{}-{}", kind.status(), group.id),
            Line::MorePending(_) => "more-pending".to_owned(),
        }
    }
}

/// What the list shows, top to bottom.
pub fn lines(s: &State) -> Vec<Line> {
    let mine = &s.features.groups.mine;
    let visible = mine.visible();
    let order = mine.full_order();
    let position = |group: &GroupRow| {
        if !mine.can_reorder() {
            return None;
        }
        order.iter().position(|id| *id == group.id).map(|at| at + 1)
    };
    if mine.editing {
        return visible.into_iter().map(|group| Line::Group(group.clone(), position(group))).collect();
    }
    let me = s.store.me();
    let mut lines = Vec::new();
    let add = |lines: &mut Vec<Line>, section: Section, content: Vec<Line>| {
        if content.is_empty() {
            return;
        }
        lines.push(Line::Header(section, content.len()));
        if mine.is_open(section) {
            lines.extend(content);
        }
    };
    let pending: Vec<Line> = [(Kind::Invited, &mine.invited), (Kind::Requested, &mine.requested)]
        .into_iter()
        .flat_map(|(kind, list)| list.iter().map(move |group| Line::Pending(group.clone(), kind)))
        .collect();
    let total = pending.len();
    add(&mut lines, Section::Pending, pending);
    if total > first_pending(s) && mine.is_open(Section::Pending) {
        // The section is all there is so far: its heading, then its rows.
        if !mine.all_pending {
            lines.truncate(1 + first_pending(s));
        }
        lines.push(Line::MorePending(total));
    }
    for (section, owned) in [(Section::Own, true), (Section::Joined, false)] {
        let content = visible
            .iter()
            .filter(|group| group.owned_by(me) == owned)
            .map(|group| Line::Group((*group).clone(), None))
            .collect();
        add(&mut lines, section, content);
    }
    let blocked = mine.blocked.iter().map(|group| Line::Pending(group.clone(), Kind::Blocked)).collect();
    add(&mut lines, Section::Blocked, blocked);
    lines
}

/// The filter bar's part that belongs to this page.
pub fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let mine = &s.features.groups.mine;
    let mut out = Vec::new();
    let can_order = mine.order_unavailable.is_none();
    if !mine.editing {
        out.push(
            search(
                k,
                "my-groups-search",
                &mine.search,
                &i18n::display("dialog.user.action.search_groups"),
                |s: &mut State| &mut s.features.groups.mine.search,
            )
            .grow(1.0)
            .min_w(160.0)
            .max_w(260.0),
        );
        let choices: Vec<Sort> = Sort::ALL.into_iter().filter(|sort| *sort != Sort::InGame || can_order).collect();
        let labels = choices.iter().map(|sort| i18n::display(sort.key())).collect();
        let current = choices.iter().position(|sort| *sort == mine.sort()).unwrap_or(0);
        out.push(select(s, k, layer, ("my-groups-sort", &i18n::display("dialog.screenshot_metadata.sort")), labels, current, move |s, at, _| {
            s.features.groups.mine.sort = choices.get(at).copied();
        }));
    }
    let count = counted("view.my_groups.group_count", "ui.groups.group_count", mine.groups.len(), "{count} group", "{count} groups");
    out.push(text(count).font(k.ty.small).color(k.c.text_muted));
    out.push(spacer());
    out.push(icon_button(
        k,
        "my-groups-refresh",
        &icons::REFRESH_CW,
        &i18n::display("common.actions.refresh"),
        |s, _| load::reload(s),
    ));
    let label = if mine.editing {
        i18n::display("view.my_groups.exit_edit_mode")
    } else {
        i18n::display("view.my_groups.edit_mode")
    };
    out.push(button(k, "my-groups-edit", &label, ButtonVariant::Neutral, |s, _| toggle_edit(s)));
    out
}

fn more_pending(s: &State, k: &Kit, total: usize) -> El {
    let label = if s.features.groups.mine.all_pending {
        i18n::t("ui.groups.show_fewer", "Show fewer")
    } else {
        i18n::t("ui.groups.show_all", "Show all ({count})").replace("{count}", &total.to_string())
    };
    let toggle = button(k, "my-groups-more-pending", &label, ButtonVariant::Ghost, |s, _| {
        let mine = &mut s.features.groups.mine;
        mine.all_pending = !mine.all_pending;
    });
    row().w_full().h(rows::ROW).items_center().justify_center().child(toggle)
}

pub fn toggle_edit(s: &mut State) {
    let mine = &mut s.features.groups.mine;
    mine.editing = !mine.editing;
    mine.selected.clear();
    mine.drag = None;
    if mine.editing {
        if mine.order_unavailable.is_none() {
            mine.search = rune::TextEdit::default();
            mine.sort = Some(Sort::InGame);
        }
        load::order(s);
    }
}

fn hint(s: &State) -> String {
    let mine = &s.features.groups.mine;
    match &mine.order_unavailable {
        Some(reason) => i18n::display_with("view.my_groups.order_unavailable", &[("reason", reason)]),
        None if s.store.connection.game_running => i18n::display("view.my_groups.order_game_running"),
        None => i18n::display("view.my_groups.order_hint"),
    }
}

/// The bar under the list while editing.
fn selection(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mine = &s.features.groups.mine;
    let visible = mine.visible();
    let selected: Vec<GroupRow> =
        visible.iter().filter(|group| mine.selected.contains(&group.id)).map(|group| (*group).clone()).collect();
    let me = s.store.me();
    let leavable = selected.iter().filter(|group| !group.owned_by(me)).count();
    let all = !visible.is_empty() && selected.len() == visible.len();
    let status = match mine.progress {
        Some((current, total)) => i18n::display_with(
            "view.my_groups.batch_progress",
            &[("current", &current.to_string()), ("total", &total.to_string())],
        ),
        None => i18n::display_with("view.my_groups.selected_count", &[("count", &selected.len().to_string())]),
    };
    let ids: Vec<String> = visible.iter().map(|group| group.id.clone()).collect();
    let all_label = if all {
        i18n::display("view.tools.gallery_selection.deselect_all")
    } else {
        i18n::display("view.tools.gallery_selection.select_all")
    };
    let mut bar = row()
        .key("my-groups-selection")
        .w_full()
        .px(20.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .fill(k.c.surface_raised)
        .child(text(status).font(k.ty.ui_medium).color(k.c.text_base));
    if mine.progress.is_some() {
        bar = bar.child(rune_kit::Spinner::new().build(k));
    }
    bar = bar.child(button(k, "select-all", &all_label, ButtonVariant::Ghost, move |s, _| {
        s.features.groups.mine.selected = if all { Default::default() } else { ids.iter().cloned().collect() };
    }));
    bar = bar.child(spacer());
    if selected.is_empty() || mine.progress.is_some() {
        return bar;
    }
    bar = bar.child(button(k, "clear-selection", &i18n::display("common.actions.clear"), ButtonVariant::Ghost, |s, _| {
        s.features.groups.mine.selected.clear();
    }));
    let trigger = button(
        k,
        "visibility-button",
        &i18n::display("dialog.group.actions.visibility"),
        ButtonVariant::Neutral,
        |s, _| s.ui.toggle("my-groups-visibility"),
    );
    let targets = selected.clone();
    let list = rows::visibility_items(menu(s, "my-groups-visibility", trigger), None, move |s, value| {
        actions::set_visibility(s, targets.clone(), value);
    });
    bar = bar.child(list.build(k, layer));
    if leavable > 0 {
        let label = if leavable < selected.len() {
            i18n::display_with("view.my_groups.leave_partial", &[("count", &leavable.to_string())])
        } else {
            i18n::display("view.my_groups.leave")
        };
        bar = bar.child(button(k, "leave-selected", &label, ButtonVariant::Danger, move |s, _| {
            actions::leave(s, selected.clone());
        }));
    } else {
        bar = bar.child(note(k, &i18n::display("view.my_groups.leave_owner_locked")));
    }
    bar
}

pub fn content(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mine = &s.features.groups.mine;
    if mine.groups.is_empty() && !matches!(mine.load, Load::Ready) {
        if let Some(state) = ui::loading(k, &mine.load, |s, _| load::reload(s)) {
            return state;
        }
    }
    let lines = Rc::new(lines(s));
    let mut body = col().w_full().h_full().min_h(0.0);
    if mine.editing {
        body = body.child(note(k, &hint(s)).key("order-hint").px(20.0).pb(8.0));
    }
    if lines.is_empty() {
        let detail = if mine.search.text.trim().is_empty() {
            i18n::display("view.my_groups.empty_description")
        } else {
            i18n::display("view.my_groups.empty_search")
        };
        return ui::empty(k, &icons::USERS_ROUND, &i18n::display("view.my_groups.empty_title"), &detail, None);
    }
    let kit = k.clone();
    let keys = lines.clone();
    let list_lines = lines.clone();
    let heads = lines.clone();
    let list = ui::flow(
        s,
        "my-groups-list",
        // Moving a group up or down only makes sense in one column.
        if mine.editing { f32::MAX } else { COLUMN },
        list_lines.len(),
        rows::ROW,
        move |at| !matches!(heads.get(at), Some(Line::Group(..) | Line::Pending(..))),
        move |_, at| Cow::Owned(keys.get(at).map_or_else(String::new, Line::key)),
        move |s, at| {
            match list_lines.get(at) {
                Some(Line::Header(section, count)) => {
                    let section = *section;
                    header(
                        &kit,
                        &format!("section-{section:?}"),
                        &i18n::display(section.title_key()),
                        *count,
                        s.features.groups.mine.is_open(section),
                        move |s, _| load::toggle_section(s, section),
                    )
                    .h(rows::ROW)
                }
                Some(Line::Group(group, position)) => rows::membership(s, &kit, group, *position),
                Some(Line::Pending(group, kind)) => rows::pending(s, &kit, group, *kind),
                Some(Line::MorePending(total)) => more_pending(s, &kit, *total),
                None => col(),
            }
        },
    );
    body = body.child(col().w_full().grow(1.0).h(0.0).child(list));
    rows::overlays(s, k, layer);
    if mine.editing {
        body = body.child(selection(s, k, layer));
    }
    body
}
