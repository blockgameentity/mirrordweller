//! The top bar: the one search for everything, and the window's own switches.

mod seen;
mod shortcuts;

use rune::{El, PointerPress, el, icon, row, spacer, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, MenuItem};

use super::{panel, slice};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::{icons, logo};

pub(super) use seen::mark_all_read;
pub(super) use shortcuts::overlay as shortcuts_overlay;

pub(super) fn build(s: &State, k: &Kit) -> El {
    let phone = super::is_phone(s);
    let bar = row()
        .key("titlebar")
        .w_full()
        .h(44.0)
        .pl(if phone { 10.0 } else { 14.0 })
        .pr(if phone { 6.0 } else { 8.0 })
        .gap(6.0)
        .items_center()
        .fill(k.c.bg_deep)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted);
    if s.window_sidebar_mode {
        return bar.child(spacer()).child(sidebar_switch(s, k));
    }
    if phone {
        return bar
            .child(
                text(super::page::heading(s))
                    .key("page-title")
                    .font(rune::TextStyle::new(18.0, 650.0))
                    .color(k.c.text_base)
                    .truncate()
                    .grow(1.0)
                    .w(0.0),
            )
            .child(
                glyph_button(&icons::SEARCH, &i18n::display("common.actions.search"))
                    .on_press(open_search)
                    .build(k)
                    .key("open-search"),
            )
            .children(update_slot(s, k, true))
            .child(actions(s, k, true));
    }
    let narrow = slice::read(s, |sh| sh.width > 0.0 && sh.width < super::NARROW_WINDOW);
    let search_w = if super::is_ultrawide(s) {
        580.0
    } else if narrow {
        300.0
    } else {
        460.0
    };
    bar.child(icon(&logo::MARK, 20.0).color(k.c.text_base))
        .child(text(crate::TITLE).font(k.ty.ui_medium).color(k.c.text_base))
        .children(crate::release::build_label().map(|label| {
            text(label.to_owned()).font(k.ty.small).color(k.c.text_faint)
        }))
        .child(spacer())
        .child(search(k, search_w))
        .child(spacer())
        .children(update_slot(s, k, false))
        .child(actions(s, k, false))
}

fn search(k: &Kit, width: f32) -> El {
    let placeholder = i18n::t("ui.shell.search_hint", "Find a person, world, group, setting or action");
    row()
        .key("open-search")
        .role("button")
        .label(i18n::display("common.actions.search"))
        .focusable(true)
        .w(width)
        .shrink()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .fill(k.c.surface_base)
        .border(1.0, k.c.border_muted)
        .hover_fill(k.c.hover)
        .on_press(open_search)
        .child(icon(&icons::SEARCH, 14.0).color(k.c.icon_muted))
        .child(
            text(placeholder)
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .truncate()
                .grow(1.0)
                .w(0.0),
        )
        .child(text("Ctrl K").font(k.ty.small).color(k.c.text_faint))
}

fn open_search(s: &mut State) {
    if !s.quick_search_open {
        s.toggle_quick_search();
    }
}

/// Always as wide as its icon on desktop, so the bar holds still when an update appears.
fn update_slot(s: &State, k: &Kit, compact: bool) -> Option<El> {
    let available = slice::read(s, |sh| {
        sh.live.ancillary["appUpdateStatus"]["hasAvailableUpdate"].as_bool().unwrap_or(false)
    });
    if !available {
        return (!compact).then(|| row().key("update-slot").w(34.0).h(28.0).items_center());
    }
    let label = i18n::display("service.background_maintenance.label.vrcx_update_available");
    Some(
        row()
            .key("update-slot")
            .w(34.0)
            .h(28.0)
            .items_center()
            .child(
                glyph_button(&icons::DOWNLOAD, &label)
                    .on_press(|s: &mut State| s.ui.open = Some("maintenance:updater".into()))
                    .build(k)
                    .key("update-available"),
            )
            .child(el().size(6.0, 6.0).radius(3.0).fill(k.c.text_accent).ml(-8.0).mb(14.0)),
    )
}

fn glyph_button(glyph: &'static rune::Icon, label: &str) -> IconButton {
    IconButton::new(glyph).variant(IconButtonVariant::GhostMuted).label(label).help(label)
}

fn actions(s: &State, k: &Kit, phone: bool) -> El {
    let unseen = s.notification_unseen;
    let inbox = if unseen == 0 {
        i18n::t("ui.command.inbox", "Inbox")
    } else {
        i18n::t("ui.shell.inbox_new", "Inbox, {count} new").replace("{count}", &unseen.to_string())
    };
    let closes = panel::closes(s);
    let mut dock_toggle = glyph_button(
        &icons::PANEL_RIGHT,
        &i18n::display(if closes {
            "app_menu.hide_friends_sidebar"
        } else {
            "app_menu.show_friends_sidebar"
        }),
    )
    .on_press(panel::toggle)
    .build(k)
    .expanded(closes)
    .key("toggle-dock");
    if phone && panel::among_friends(s) {
        dock_toggle = dock_toggle.fill(k.c.surface_raised);
    }
    row()
        .key("titlebar-actions")
        .items_center()
        .gap(2.0)
        .child(inbox_button(k, &inbox, unseen))
        .children((!phone).then(|| always_on_top(s, k)).flatten())
        .children((!phone).then(|| sidebar_switch(s, k)))
        .child(dock_toggle)
}

/// The icon and its count are one button.
fn inbox_button(k: &Kit, label: &str, unseen: usize) -> El {
    row()
        .key("open-inbox")
        .role("button")
        .label(label.to_owned())
        .help(label.to_owned())
        .focusable(true)
        .h(28.0)
        .px(7.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(|s: &mut State, tx| super::go(s, Route::Notification, tx))
        .on_secondary_press(|s: &mut State, at: PointerPress, _tx| {
            slice::edit(s, |sh| {
                sh.context = Some(slice::Context { target: slice::Target::Inbox, at });
            });
        })
        .child(icon(&icons::INBOX, 16.0).color(k.c.icon_muted))
        .children((unseen > 0).then(|| {
            text(unseen.min(99).to_string()).font(k.ty.small_medium).color(k.c.text_accent)
        }))
}

fn sidebar_switch(s: &State, k: &Kit) -> El {
    let on = s.window_sidebar_mode;
    let label = i18n::display(if on {
        "app_menu.restore_full_window"
    } else {
        "app_menu.enter_sidebar_mode"
    });
    glyph_button(if on { &icons::MAXIMIZE2 } else { &icons::MINIMIZE2 }, &label)
        .on_press(toggle_sidebar_mode)
        .build(k)
        .key("sidebar-mode")
}

/// The desktop feature resizes and remembers the window.
fn toggle_sidebar_mode(s: &mut State) {
    s.window_sidebar_mode = !s.window_sidebar_mode;
    crate::features::desktop::app::poke();
}

/// Where the old app had it, and on the same systems: elsewhere the window
/// manager decides what stays on top.
fn always_on_top(s: &State, k: &Kit) -> Option<El> {
    if !cfg!(any(windows, target_os = "macos")) {
        return None;
    }
    let on = s.window_always_on_top;
    let state = i18n::display(if on { "status_bar.card.on" } else { "status_bar.card.off" });
    let label = i18n::labelled(i18n::display("app_menu.always_on_top"), &state);
    let button = glyph_button(if on { &icons::PIN } else { &icons::PIN_OFF }, &label)
        .on_press(|s: &mut State| {
            s.window_always_on_top = !s.window_always_on_top;
            crate::features::desktop::app::poke();
        })
        .build(k)
        .expanded(on)
        .key("always-on-top");
    Some(if on { button.fill(k.c.surface_raised) } else { button })
}

/// The inbox button's right-click menu.
pub(super) fn inbox_menu(k: &Kit, layer: &mut Vec<El>, at: PointerPress) {
    super::dock::self_menu::at("shell-inbox-menu", at, k, layer, |menu| {
        menu.item(
            MenuItem::new(i18n::display("nav_menu.mark_all_read"))
                .icon(&icons::CHECK_CHECK)
                .on_select_tx(|s: &mut State, tx| {
                    super::dock::self_menu::close(s);
                    mark_all_read(s, tx);
                }),
        )
    });
}
