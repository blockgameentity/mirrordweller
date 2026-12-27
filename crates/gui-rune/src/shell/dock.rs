//! The side dock: the friends list and its tabs, or whoever or whatever was
//! opened last.

pub(super) mod actions;
mod badges;
mod colour;
pub(super) mod facts;
mod friends;
mod groups;
mod groups_view;
pub(super) mod groups_data;
pub(super) mod hover;
pub(super) mod looks;
pub mod menus;
pub(crate) use menus::{can_self_invite, self_invite};
mod model;
pub(super) mod open_instance;
pub(super) mod places;
pub(super) mod prefs;
pub(super) mod rooms;
mod rooms_view;
mod place_rows;
mod rows;
pub(super) mod self_header;
pub(super) mod self_menu;
mod self_place;
mod settings;
mod tab_dialog;
pub(super) mod tabs;
pub(super) mod text;

use rune::{El, TextEdit, col, el, row, spacer};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};

use super::slice;
use crate::features::FEATURES;
use crate::i18n;
use crate::sidepanel::{SystemTab, TabItem};
use crate::state::State;
use crate::ui::{self, icons};

pub(super) const WIDTH: f32 = 316.0;
const NARROW_WIDTH: f32 = 264.0;
const PORTRAIT_WIDTH: f32 = 284.0;
const ULTRAWIDE_WIDTH: f32 = 352.0;

/// The dock's width in a window `window` wide: narrow windows keep the page.
#[must_use]
pub(super) fn width_in(window: f32) -> f32 {
    if window >= super::ULTRAWIDE_WINDOW {
        ULTRAWIDE_WIDTH
    } else if window > 0.0 && window < super::NARROW_WINDOW {
        NARROW_WIDTH
    } else {
        WIDTH
    }
}

fn list_width(s: &State) -> f32 {
    if super::is_portrait(s) {
        return PORTRAIT_WIDTH;
    }
    width_in(slice::read(s, |sh| sh.width))
}

/// Room for more than a glance, where the window has it.
const DETAIL_WIDTH: f32 = 420.0;
const ULTRAWIDE_DETAIL_WIDTH: f32 = 500.0;

fn detail_column_width(s: &State) -> f32 {
    if super::is_ultrawide(s) { ULTRAWIDE_DETAIL_WIDTH } else { DETAIL_WIDTH }
}

/// How wide what is open is drawn beside the page.
pub(super) fn detail_width(s: &State) -> f32 {
    if super::is_wide(s) { detail_column_width(s) } else { list_width(s) }
}

/// Whether what is open and the friends list stand side by side.
pub(super) fn both(s: &State) -> bool {
    super::is_wide(s) && s.dialog.is_open() && super::panel::list_wanted(s)
}

/// How wide the side columns are together.
pub(super) fn width(s: &State) -> f32 {
    let list = list_width(s);
    if !super::is_wide(s) || !s.dialog.is_open() {
        list
    } else if both(s) {
        detail_column_width(s) + list
    } else {
        detail_column_width(s)
    }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let column = |key: &'static str, width: f32, body: El| {
        col()
            .key(key)
            .h_full()
            .w(width)
            .pt(8.0)
            .fill(k.c.bg_deep)
            .border_sides([0.0, 0.0, 0.0, 1.0], k.c.border_muted)
            .child(body.w_full().grow(1.0).min_h(0.0))
    };
    if !super::is_wide(s) {
        return column("dock", width(s), list_or_detail(s, k, layer));
    }
    // The list has the same place whether something is open beside it or not, or it would
    // start over at its top.
    let open = s.dialog.is_open();
    let beside = open.then(|| column("dock-detail", detail_column_width(s), detail(s, k, layer, false)));
    let friends = (!open || both(s)).then(|| column("dock", list_width(s), list(s, k, layer)));
    row().key("dock-sides").h_full().items_stretch().children(beside).children(friends)
}

/// The list, or what was opened over it.
fn list_or_detail(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    if !s.dialog.is_open() {
        return ui::stacked("dock-body", list(s, k, layer), None);
    }
    // The menus of a list that cannot be reached stay shut.
    let under = list(s, k, &mut Vec::new());
    ui::stacked("dock-body", under, Some(detail(s, k, layer, false)))
}

/// The list with nothing around it, for the window's sidebar mode.
pub(super) fn full(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let body = list_or_detail(s, k, layer).w_full().grow(1.0).min_h(0.0);
    col().key("dock").w_full().h_full().min_h(0.0).pt(8.0).fill(k.c.bg_deep).child(body)
}

/// The dock's menus, cards and dialogs, shared with the rest of the shell.
pub(super) fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    menus::overlay(s, k, layer);
    tab_dialog::overlay(s, k, layer);
    settings::overlay(s, k, layer);
}

pub(super) fn hover_overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    hover::overlay(s, k, layer);
}

pub(super) fn demo_hover(s: &mut State, name: &str) {
    friends::demo_hover(s, name);
}

/// The open entity, with the way back above it.
pub(super) fn detail(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let trail = &s.dialog.breadcrumbs;
    let back = match trail.len() {
        // With no friends list under it, what lies there is the page.
        0 | 1 if !super::panel::friends_under(s) => super::page::place(s),
        0 | 1 => i18n::display("side_panel.friends"),
        n => trail[n - 2].label.clone(),
    };
    let tool = |glyph, key: &'static str, label: String| {
        IconButton::new(glyph)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.clone())
            .help(label)
            .on_press(move |s: &mut State| match key {
                "detail-wide" => s.ui.detail_wide = !s.ui.detail_wide,
                _ => super::close_detail(s),
            })
            .build(k)
            .key(key)
    };
    let widen = if wide {
        i18n::t("ui.shell.show_beside", "Show beside the page")
    } else {
        i18n::t("ui.shell.open_full", "Open full page")
    };
    let head = row()
        .key("detail-head")
        .w_full()
        .h(40.0)
        .px(8.0)
        .gap(2.0)
        .items_center()
        .child(ui::back_button(k, "detail-back", &back, super::back))
        .child(spacer())
        // In a tiny window there is no beside.
        .children((!super::is_tiny(s)).then(|| {
            tool(if wide { &icons::MINIMIZE2 } else { &icons::MAXIMIZE2 }, "detail-wide", widen)
        }))
        .child(tool(&icons::X, "detail-close", i18n::display("common.actions.close")));
    let body = FEATURES
        .iter()
        .find_map(|feature| (feature.detail)(s, k, layer, wide))
        .unwrap_or_else(|| el().w_full().h_full());
    // Whoever is shown next comes in from the edge, over the bar with the way back.
    let shown = s.dialog.active.as_ref().map_or_else(String::new, |it| it.entity_id.clone());
    let body = ui::motion::slide_in(col().key(format!("detail-{shown}")).w_full().grow(1.0).min_h(0.0).child(body.w_full().grow(1.0).min_h(0.0)));
    col()
        .key("detail")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(head)
        .child(body)
}

fn list(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let active = tabs::active(s);
    let settings = settings::button_with_popover(s, k, layer);
    let placeholder =
        i18n::display(crate::sidepanel::filter_placeholder(&s.side_panel_layout, &active));
    let mut filter = TextInput::new(&s.side_panel_filter)
        .label(placeholder.clone())
        .placeholder(placeholder)
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.side_panel_filter });
    if !s.side_panel_filter.text.is_empty() {
        filter = filter.clear_button();
    }
    let filter = filter.build(k).key("friends-filter");
    let head = col()
        .w_full()
        .gap(6.0)
        .pb(6.0)
        // The friend rows' side margins, so its nameplate and frame line up.
        .children(self_header::build(s, k, layer).map(|header| col().w_full().px(4.0).child(header)))
        .child(
            row()
                .w_full()
                .pr(8.0)
                .items_center()
                .child(tabs::rail(s, k).grow(1.0).w(0.0))
                .child(settings),
        )
        .child(col().w_full().px(8.0).child(filter));
    let body = match s.side_panel_layout.iter().find(|item| item.id() == active) {
        Some(TabItem::System { key: SystemTab::Groups, .. }) => groups::list(s, k),
        Some(TabItem::WorldRooms { world_id, .. }) => rooms::list(s, k, world_id),
        found => {
            let only = match found {
                Some(TabItem::FavoriteCollection { source_group_keys, .. }) => {
                    Some(source_group_keys.as_slice())
                }
                _ => None,
            };
            ui::loading(k, &s.store.roster.load, |s, tx| {
                (crate::features::people::FEATURE.opened)(s, s.route, tx);
            })
            .unwrap_or_else(|| friends::list(s, k, only))
        }
    };
    let body = ui::motion::rise(col().key(format!("dock-list-{active}")).w_full().grow(1.0).min_h(0.0).child(body.w_full().grow(1.0).min_h(0.0)));
    col().key("dock-list").w_full().h_full().min_h(0.0).child(head).child(body)
}
