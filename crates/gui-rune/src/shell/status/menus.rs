//! The right-click menus of the status bar and its switches.

use rune::{El, PointerPress};
use rune_kit::{Kit, Menu, MenuItem};

use super::controls::{run, widget_call};
use super::stored_clocks;
use crate::i18n;
use crate::shell::dock::self_menu::close;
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
            close(s);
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

/// Custom status, each page and AFK, then the settings.
fn chatbox_menu(s: &State, mut menu: Menu) -> Menu {
    let (config, afk) = slice::read(s, |sh| {
        (sh.live.chatbox_config.clone(), sh.live.chatbox_status["manualAfk"] == true)
    });
    let custom = config["statusEnabled"] == true;
    menu = menu.item(
        MenuItem::new(i18n::display("view.tools.chatbox.pages.enabled"))
            .checked(custom)
            .on_select(move |s: &mut State| {
                run(s, "app__chatbox_status_enabled_set", move |host| {
                    host.chatbox().set_status_enabled(!custom).map(|_| ()).map_err(|e| e.to_string())
                });
            }),
    );
    let pages = config["pages"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !pages.is_empty() {
        menu = menu.separator().group_label(i18n::display("status_bar.chatbox_pages"));
    }
    for (index, page) in pages.iter().enumerate() {
        let (id, on) = (page["id"].as_str().unwrap_or_default().to_owned(), page["enabled"] == true);
        let number = (index + 1).to_string();
        let lines: Vec<String> = page["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| line["template"].as_str())
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|line| !line.is_empty())
            .collect();
        let name = i18n::display_with("view.tools.chatbox.pages.page", &[("index", &number)]);
        let mut entry = MenuItem::new(name).checked(on).disabled(!custom).on_select(
            move |s: &mut State| {
                let id = id.clone();
                run(s, "app__chatbox_page_enabled_set", move |host| {
                    let done = host.chatbox().set_page_enabled(&id, !on);
                    done.map(|_| ()).map_err(|e| e.to_string())
                });
            },
        );
        if !lines.is_empty() {
            entry = entry.description(lines.join(" / "));
        }
        menu = menu.item(entry);
    }
    menu.separator()
        .item(
            MenuItem::new(i18n::display("view.tools.chatbox.afk.go_afk")).checked(afk).on_select(
                move |s: &mut State| {
                    run(s, "app__chatbox_afk_set", move |host| {
                        host.chatbox().set_manual_afk(!afk);
                        Ok(())
                    });
                },
            ),
        )
        .separator()
        .item(
            MenuItem::new(i18n::display("status_bar.chatbox_open"))
                .icon(&icons::SETTINGS)
                .on_select_tx(|s: &mut State, tx| {
                    close(s);
                    crate::shell::go(s, crate::state::Route::Chatbox, tx);
                }),
        )
}

fn bar_menu(s: &State, mut menu: Menu) -> Menu {
    let (_, count) = stored_clocks(s);
    for segment in Segment::ALL {
        // No clocks at all is the same as the clocks being off.
        let none = segment == Segment::Clocks && count == 0;
        let on = s.status_bar.is_visible(segment) && !none;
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
                .on_select(move |s: &mut State| {
                    if none {
                        config::set(s, config::STATUS_CLOCK_COUNT, "1".to_owned());
                    }
                    config::set_segment(s, segment, !on);
                }),
        );
    }
    let clocks = s.status_bar.is_visible(Segment::Clocks);
    menu = menu.separator().group_label(i18n::display("status_bar.clocks"));
    for wanted in 1..=3 {
        let chosen = clocks && wanted == count;
        menu = menu.item(MenuItem::new(wanted.to_string()).checked(chosen).on_select(
            move |s: &mut State| {
                config::set(s, config::STATUS_CLOCK_COUNT, wanted.to_string());
                config::set_segment(s, Segment::Clocks, true);
            },
        ));
    }
    menu.separator().item(
        MenuItem::new(i18n::display("status_bar.modify_proxy_address"))
            .icon(&icons::SERVER_COG)
            .on_select(|s: &mut State| {
                close(s);
                crate::features::login::open_proxy_settings(s);
            }),
    )
}

/// The chatbox and widget switches have menus of their own.
pub(super) fn context_menu(s: &State, k: &Kit, layer: &mut Vec<El>, target: &slice::Target, at: PointerPress) {
    match target {
        slice::Target::Chatbox => {
            crate::shell::dock::self_menu::at("shell-chatbox-menu", at, k, layer, |menu| {
                chatbox_menu(s, menu)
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
