//! The right-click menus of the status bar and its switches.

use rune::{El, PointerPress};
use rune_kit::{Kit, Menu, MenuItem};

use super::controls::{run, widget_call};
use super::stored_clocks;
use crate::i18n;
use crate::shell::{config, slice};
use crate::state::State;
use crate::statusbar::Segment;
use crate::ui::icons;

fn widget_menu(s: &State, mut menu: Menu) -> Menu {
    let widget = slice::read(s, |sh| sh.live.ancillary["desktopWidgetState"].clone());
    if widget["enabled"] != true {
        return menu;
    }
    menu = menu.item(MenuItem::new(i18n::display("desktop_widget.tray.show")).on_select(
        |s: &mut State| {
            run(s, "app__desktop_widget_show", |host| {
                host.desktop_widget().bring_to_front();
                Ok(())
            });
        },
    ));
    menu.item(
        MenuItem::new(i18n::display("desktop_widget.menu.pin"))
            .checked(widget["pinned"] == true)
            .on_select(|s: &mut State| {
                widget_call(s, "app__desktop_widget_pinned_toggle", |w| w.toggle_pinned());
            }),
    )
    .item(
        MenuItem::new(i18n::display("desktop_widget.menu.click_through"))
            .checked(widget["clickThrough"] == true)
            .on_select(|s: &mut State| {
                widget_call(s, "app__desktop_widget_click_through_toggle", |w| {
                    w.toggle_click_through()
                });
            }),
    )
}

fn bar_menu(s: &State, mut menu: Menu) -> Menu {
    for segment in Segment::ALL {
        let on = s.status_bar.is_visible(segment);
        let name = match segment {
            Segment::Vrchat => "VRChat".to_owned(),
            Segment::Steamvr => "SteamVR".to_owned(),
            Segment::Proxy => i18n::display("status_bar.proxy"),
            Segment::Ws => i18n::display("status_bar.realtime_connection"),
            Segment::InstanceQueue => i18n::display("status_bar.instance_queue"),
            Segment::NowPlaying => i18n::display("status_bar.now_playing"),
            Segment::Uptime => i18n::display("status_bar.app_uptime"),
            Segment::Zoom => i18n::display("status_bar.zoom"),
            Segment::Clocks => i18n::display("status_bar.clocks"),
            Segment::Servers => i18n::display("status_bar.servers"),
        };
        menu = menu.item(
            MenuItem::new(name)
                .checked(on)
                .on_select(move |s: &mut State| config::set_segment(s, segment, !on)),
        );
    }
    let (_, count) = stored_clocks(s);
    menu = menu.separator().group_label(i18n::display("status_bar.clocks"));
    for wanted in 0..=3 {
        let name = if wanted == 0 {
            i18n::display("status_bar.clocks_none")
        } else {
            wanted.to_string()
        };
        menu = menu.item(MenuItem::new(name).checked(wanted == count).on_select(
            move |s: &mut State| {
                config::set(s, config::STATUS_CLOCK_COUNT, wanted.to_string());
                if wanted > 0 {
                    config::set_segment(s, Segment::Clocks, true);
                }
            },
        ));
    }
    menu.separator().item(
        MenuItem::new(i18n::display("status_bar.modify_proxy_address"))
            .icon(&icons::SERVER_COG)
            .on_select(crate::features::login::open_proxy_settings),
    )
}

/// The chatbox and widget switches have menus of their own.
pub(super) fn context_menu(s: &State, k: &Kit, layer: &mut Vec<El>, target: &slice::Target, at: PointerPress) {
    match target {
        slice::Target::Chatbox => {
            crate::shell::dock::self_menu::at("shell-chatbox-menu", at, k, layer, |menu| {
                menu.item(
                    MenuItem::new(i18n::display("view.tools.chatbox.title"))
                        .icon(&icons::SETTINGS)
                        .on_select_tx(|s: &mut State, tx| {
                            crate::shell::go(s, crate::state::Route::Chatbox, tx);
                        }),
                )
            });
        }
        slice::Target::Widget => {
            crate::shell::dock::self_menu::at("shell-widget-menu", at, k, layer, |menu| {
                widget_menu(s, menu)
            });
        }
        _ => crate::shell::dock::self_menu::at("shell-bar-menu", at, k, layer, |menu| {
            bar_menu(s, menu)
        }),
    }
}
