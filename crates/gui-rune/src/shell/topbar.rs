//! The top bar: the app menu, the one search for everything, and the window's
//! own switches.

mod seen;
mod shortcuts;

use rune::{El, PointerPress, Tx, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use super::{config, panel, slice};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;

pub(super) use seen::mark_all_read;
pub(super) use shortcuts::overlay as shortcuts_overlay;

const APP_MENU: &str = "shell-app-menu";
const ISSUES: &str = "https://github.com/Map1en/VRCX-0/issues";
const SOURCE: &str = "https://github.com/Map1en/VRCX-0";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";
/// The window in sidebar mode: the friends list and the status bar.
const SIDEBAR_SIZE: (f32, f32) = (380.0, 820.0);
const FULL_SIZE: (f32, f32) = (1280.0, 800.0);

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let bar = row()
        .key("titlebar")
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .fill(k.c.bg_deep)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(app_menu(s, k, layer));
    if s.window_sidebar_mode {
        return bar.child(spacer()).child(sidebar_switch(s, k));
    }
    let narrow = slice::read(s, |sh| sh.width > 0.0 && sh.width < super::NARROW_WINDOW);
    bar.child(text("VRCX-0").font(k.ty.ui_medium).color(k.c.text_base))
        .child(spacer())
        .child(search(k, if narrow { 300.0 } else { 460.0 }))
        .child(spacer())
        .children(update_button(s, k))
        .child(actions(s, k))
}

fn search(k: &Kit, width: f32) -> El {
    row()
        .key("open-search")
        .role("button")
        .label("Search")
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
            text("Find a person, world, group, setting or action")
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

fn update_button(s: &State, k: &Kit) -> Option<El> {
    let available = slice::read(s, |sh| {
        sh.live.ancillary["appUpdateStatus"]["hasAvailableUpdate"].as_bool().unwrap_or(false)
    });
    available.then(|| {
        Button::new(i18n::display("app_menu.check_updates"))
            .variant(ButtonVariant::Ghost)
            .icon(&icons::DOWNLOAD)
            .on_press(|s: &mut State| s.ui.open = Some("maintenance:updater".into()))
            .build(k)
            .key("update-available")
    })
}

fn glyph_button(glyph: &'static rune::Icon, label: &str) -> IconButton {
    IconButton::new(glyph).variant(IconButtonVariant::GhostMuted).label(label).help(label)
}

fn actions(s: &State, k: &Kit) -> El {
    let unseen = s.notification_unseen;
    let inbox = if unseen == 0 { "Inbox".to_owned() } else { format!("Inbox, {unseen} new") };
    let panel_open = panel::visible(s);
    row()
        .key("titlebar-actions")
        .items_center()
        .gap(2.0)
        .child(
            row()
                .key("inbox-slot")
                .items_center()
                .on_secondary_press(|s: &mut State, at: PointerPress, _tx| {
                    slice::edit(s, |sh| {
                        sh.context = Some(slice::Context { target: slice::Target::Inbox, at });
                    });
                })
                .child(
                    glyph_button(&icons::INBOX, &inbox)
                        .on_press_tx(|s: &mut State, tx| super::go(s, Route::Notification, tx))
                        .build(k)
                        .key("open-inbox"),
                )
                .children((unseen > 0).then(|| {
                    text(unseen.min(99).to_string())
                        .key("inbox-count")
                        .font(k.ty.small_medium)
                        .color(k.c.text_accent)
                })),
        )
        .child(
            glyph_button(&icons::SPARKLES, &i18n::display("assistant.title"))
                .on_press(|s: &mut State| s.assistant.open = !s.assistant.open)
                .build(k)
                .key("open-assistant"),
        )
        .child(
            glyph_button(
                if s.dark { &icons::SUN } else { &icons::MOON },
                &i18n::display("nav_tooltip.toggle_theme"),
            )
            .on_press(toggle_theme)
            .build(k)
            .key("toggle-theme"),
        )
        .child(sidebar_switch(s, k))
        .child(
            glyph_button(
                &icons::PANEL_RIGHT,
                &i18n::display(if panel_open {
                    "app_menu.hide_friends_sidebar"
                } else {
                    "app_menu.show_friends_sidebar"
                }),
            )
            .on_press(panel::toggle)
            .build(k)
            .expanded(panel_open)
            .key("toggle-dock"),
        )
}

fn toggle_theme(s: &mut State) {
    s.dark = !s.dark;
    let mode = if s.dark { "dark" } else { "light" };
    config::set(s, "ThemeMode", mode);
}

fn sidebar_switch(s: &State, k: &Kit) -> El {
    let on = s.window_sidebar_mode;
    let label = i18n::display(if on {
        "app_menu.restore_full_window"
    } else {
        "app_menu.enter_sidebar_mode"
    });
    glyph_button(if on { &icons::MAXIMIZE2 } else { &icons::MINIMIZE2 }, &label)
        .on_press_tx(toggle_sidebar_mode)
        .build(k)
        .key("sidebar-mode")
}

fn toggle_sidebar_mode(s: &mut State, tx: &mut Tx) {
    s.window_sidebar_mode = !s.window_sidebar_mode;
    let size = if s.window_sidebar_mode {
        let now = slice::read(s, |sh| (sh.width, sh.height));
        slice::edit(s, |sh| sh.restore_size = (now.0 > 0.0).then_some(now));
        SIDEBAR_SIZE
    } else {
        slice::read(s, |sh| sh.restore_size).unwrap_or(FULL_SIZE)
    };
    tx.resize_window(size);
}

fn open_named(name: &'static str) -> impl Fn(&mut State) + Clone + 'static {
    move |s: &mut State| s.ui.open = Some(name.into())
}

fn link(label: &str, glyph: &'static rune::Icon, url: &'static str) -> MenuItem {
    MenuItem::new(label).icon(glyph).on_select_tx(move |s: &mut State, tx| {
        if let Err(error) = tx.open_url(url) {
            s.ui.toasts.error(error.to_string());
        }
    })
}

fn page(label: &str, glyph: &'static rune::Icon, route: Route) -> MenuItem {
    MenuItem::new(label)
        .icon(glyph)
        .on_select_tx(move |s: &mut State, tx| super::go(s, route, tx))
}

/// Everything the old app and help menus did, in one place.
fn app_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = |key: &str| i18n::display(key);
    let trigger = glyph_button(&icons::MENU, "Menu")
        .on_press(|s: &mut State| s.ui.toggle(APP_MENU))
        .build(k)
        .key("app-menu-button");
    Menu::new(APP_MENU)
        .trigger(trigger)
        .open(s.ui.is_open(APP_MENU))
        .item(page(&t("app_menu.settings"), &icons::SETTINGS, Route::Settings))
        .item(page(&t("app.routes.themes"), &icons::PALETTE, Route::Themes))
        .item(
            MenuItem::new(t("app_menu.check_updates"))
                .icon(&icons::DOWNLOAD)
                .on_select(open_named("maintenance:updater")),
        )
        .item(
            MenuItem::new(t("nav_menu.changelog"))
                .icon(&icons::HISTORY)
                .on_select(open_named("maintenance:changelog")),
        )
        .separator()
        .item(
            MenuItem::new(t("app_menu.keyboard_shortcuts"))
                .icon(&icons::SQUARE_TERMINAL)
                .on_select(|s: &mut State| s.shortcuts_open = true),
        )
        .item(page(&t("app_menu.send_feedback"), &icons::SEND, Route::Settings))
        .item(link(&t("app_menu.report_issue"), &icons::FLAG, ISSUES))
        .item(link("GitHub", &icons::EXTERNAL_LINK, SOURCE))
        .item(link("Discord", &icons::MESSAGE_CIRCLE, DISCORD))
        .item(
            MenuItem::new(t("app_menu.about"))
                .icon(&icons::INFO)
                .on_select(open_named("maintenance:notices")),
        )
        .separator()
        .item(
            MenuItem::new(t("app_menu.restart"))
                .icon(&icons::REFRESH_CW)
                .on_select_tx(|_s: &mut State, tx| tx.relaunch()),
        )
        .item(
            MenuItem::new(t("app_menu.logout"))
                .icon(&icons::LOG_OUT)
                .on_select(crate::features::login::request_sign_out),
        )
        .item(
            MenuItem::new(t("app_menu.quit"))
                .icon(&icons::POWER)
                .on_select_tx(|_s: &mut State, tx| tx.quit()),
        )
        .on_close(|s: &mut State| {
            if s.ui.is_open(APP_MENU) {
                s.ui.open = None;
            }
        })
        .build(k, layer)
}

/// The inbox button's right-click menu.
pub(super) fn inbox_menu(k: &Kit, layer: &mut Vec<El>, at: PointerPress) {
    super::dock::self_menu::at("shell-inbox-menu", at, k, layer, |menu| {
        menu.item(
            MenuItem::new(i18n::display("nav_menu.mark_all_read"))
                .icon(&icons::CHECK_CHECK)
                .on_select_tx(mark_all_read),
        )
    });
}
