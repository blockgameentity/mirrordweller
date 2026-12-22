//! The side dock: the friends list and its tabs, or whoever or whatever was
//! opened last.

pub(super) mod actions;
mod colour;
mod facts;
mod friends;
mod groups;
pub(super) mod groups_data;
mod hover;
mod menus;
mod model;
pub(super) mod places;
pub(super) mod prefs;
pub(super) mod rooms;
mod rows;
pub(super) mod self_header;
pub(super) mod self_menu;
mod settings;
mod tab_dialog;
mod tabs;
pub(super) mod text;

use rune::{El, TextEdit, col, el, icon, row, spacer, text as words};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};

use super::slice;
use crate::features::FEATURES;
use crate::i18n;
use crate::sidepanel::{SystemTab, TabItem};
use crate::state::State;
use crate::store::{Friend, Place, Presence};
use crate::ui::{self, icons};

pub(super) const WIDTH: f32 = 316.0;
const NARROW_WIDTH: f32 = 264.0;

/// The dock's width in a window `window` wide: narrow windows keep the page.
#[must_use]
pub(super) fn width_in(window: f32) -> f32 {
    if window > 0.0 && window < super::NARROW_WINDOW { NARROW_WIDTH } else { WIDTH }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let width = width_in(slice::read(s, |sh| sh.width));
    let body = if s.dialog.is_open() { detail(s, k, layer, false) } else { list(s, k, layer) };
    col()
        .key("dock")
        .h_full()
        .w(width)
        .pt(8.0)
        .fill(k.c.bg_deep)
        .border_sides([0.0, 0.0, 0.0, 1.0], k.c.border_muted)
        .child(body)
}

/// The list with nothing around it, for the window's sidebar mode.
pub(super) fn full(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let body = if s.dialog.is_open() { detail(s, k, layer, false) } else { list(s, k, layer) };
    col().key("dock").w_full().h_full().min_h(0.0).pt(8.0).fill(k.c.bg_deep).child(body)
}

/// The dock's menus, cards and dialogs, shared with the rest of the shell.
pub(super) fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    menus::overlay(s, k, layer);
    hover::overlay(s, k, layer);
    tab_dialog::overlay(s, k, layer);
    settings::overlay(s, k, layer);
}

/// The open entity, with the way back above it.
pub(super) fn detail(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let trail = &s.dialog.breadcrumbs;
    let friends = i18n::display("side_panel.friends");
    let back = match trail.len() {
        0 | 1 => friends,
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
        .child(
            row()
                .key("detail-back")
                .role("button")
                .label(format!("{} {back}", i18n::display("common.actions.back")))
                .h(28.0)
                .px(6.0)
                .gap(4.0)
                .items_center()
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(super::back)
                .child(icon(&icons::CHEVRON_LEFT, 14.0).color(k.c.icon_muted))
                .child(words(back).font(k.ty.ui).color(k.c.text_muted).truncate()),
        )
        .child(spacer())
        .child(tool(
            if wide { &icons::MINIMIZE2 } else { &icons::MAXIMIZE2 },
            "detail-wide",
            widen,
        ))
        .child(tool(&icons::X, "detail-close", i18n::display("common.actions.close")));
    let body = FEATURES
        .iter()
        .find_map(|feature| (feature.detail)(s, k, layer, wide))
        .unwrap_or_else(|| el().w_full().h_full());
    col()
        .key("detail")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(head)
        .child(body.w_full().grow(1.0).min_h(0.0))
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
        .children(self_header::build(s, k, layer))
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
    col().w_full().h_full().min_h(0.0).child(head).child(body.w_full().grow(1.0).min_h(0.0))
}

/// One line on where a friend is.
#[must_use]
pub fn whereabouts(friend: &Friend) -> String {
    match &friend.presence {
        Presence::InGame(Place::Instance(_)) => "In a world you can join".to_owned(),
        Presence::InGame(Place::Private) => "In a private world".to_owned(),
        Presence::InGame(Place::Traveling) => "Traveling".to_owned(),
        Presence::InGame(Place::Unknown) => "In game".to_owned(),
        Presence::Website if friend.status_text.is_empty() => "On the website".to_owned(),
        Presence::Website => friend.status_text.clone(),
        Presence::Offline => "Offline".to_owned(),
    }
}
