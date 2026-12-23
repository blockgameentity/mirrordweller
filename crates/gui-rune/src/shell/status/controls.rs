//! The bar's clocks, zoom, switches and right-click menus.

use rune::{El, icon, row};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Popover};
use serde_json::{Value, json};
use vrcx_0_runtime_host_desktop::desktop_widget::{DesktopWidget, DesktopWidgetSnapshot};
use vrcx_0_runtime_host_desktop::notification::NotificationDoNotDisturbMode as Quiet;

use super::{open_menu, segment, stored_clocks};
use crate::i18n;
use crate::shell::{config, slice};
use crate::state::State;
use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;
use crate::statusbar::format_clock_label;
use crate::ui::{Confirm, icons};

/// An offset in whole hours from a number or `UTC±h`.
pub(super) fn parse_offset(entry: &Value) -> i64 {
    let value = entry.get("offset").or_else(|| entry.get("timezone")).unwrap_or(entry);
    let hours = value.as_f64().or_else(|| {
        let raw = value.as_str()?.trim().trim_start_matches("UTC");
        let (sign, rest) = match raw.strip_prefix('-') {
            Some(rest) => (-1.0, rest),
            None => (1.0, raw.trim_start_matches('+')),
        };
        let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "0"));
        Some(sign * (hours.parse::<f64>().ok()? + minutes.parse::<f64>().ok()? / 60.0))
    });
    #[allow(clippy::cast_possible_truncation)]
    let whole = hours.unwrap_or(0.0).round() as i64;
    whole.clamp(-12, 14)
}

fn offset_label(hours: i64) -> String {
    format_clock_label(i32::try_from(hours * 60).unwrap_or_default())
}

fn set_clock(s: &mut State, index: usize, offset: i64) {
    let (mut offsets, _) = stored_clocks(s);
    offsets[index] = offset;
    let value: Vec<Value> = offsets.iter().map(|offset| json!({ "offset": offset })).collect();
    config::set(s, config::STATUS_CLOCKS, Value::Array(value).to_string());
}

pub(super) fn clocks(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> Vec<El> {
    let (offsets, count) = stored_clocks(s);
    let count = if narrow { count.min(1) } else { count };
    let now = chrono::Utc::now();
    (0..count)
        .map(|index| {
            let offset = offsets[index];
            let time = (now + chrono::Duration::hours(offset)).format("%H:%M");
            let words = format!("{time} {}", offset_label(offset));
            let key = format!("shell-clock-{index}");
            let open = s.ui.is_open(&key);
            let toggle = key.clone();
            let trigger = segment(k, &format!("status-clock-{index}"), None, words)
                .role("button")
                .focusable(true)
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut State| s.ui.toggle(&toggle));
            let mut menu = Menu::new(key)
                .trigger(trigger)
                .open(open)
                .on_close(|s: &mut State| s.ui.open = None);
            if open {
                menu = menu.group_label(i18n::display("status_bar.timezone"));
                for zone in -12..=14 {
                    menu = menu.item(
                        MenuItem::new(offset_label(zone)).checked(zone == offset).on_select(
                            move |s: &mut State| {
                                set_clock(s, index, zone);
                                s.ui.open = None;
                            },
                        ),
                    );
                }
            }
            menu.build(k, layer)
        })
        .collect()
}

pub(super) fn zoom(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let level = format!("{}%", s.zoom_level);
    let title = i18n::display("status_bar.zoom");
    let open = s.ui.is_open("shell-zoom");
    let trigger = segment(k, "status-zoom", None, level.clone())
        .label(format!("{title} {level}"))
        .help(i18n::display("status_bar.zoom_tooltip"))
        .role("button")
        .focusable(true)
        .hover_fill(k.c.hover)
        .on_press_tx(|s: &mut State, tx| {
            s.ui.toggle("shell-zoom");
            // The keyboard goes into the popover with it.
            let ring = tx.focus_visible();
            tx.focus_when_shown("zoom-out", ring);
        });
    let mut popover = Popover::new("shell-zoom")
        .label(title)
        .trigger(trigger)
        .open(open)
        .padding(6.0)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        let step = |glyph, key: &'static str, label: String, act: fn(&mut State)| {
            IconButton::new(glyph)
                .variant(IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .on_press(act)
                .build(k)
                .key(key)
        };
        popover = popover.child(
            row()
                .gap(4.0)
                .items_center()
                .child(step(&icons::ZOOM_OUT, "zoom-out", i18n::display("app_menu.zoom_out"), State::zoom_out))
                .child(
                    Button::new(level)
                        .variant(ButtonVariant::Ghost)
                        .help(i18n::display("app_menu.reset_zoom"))
                        .on_press(|s: &mut State| {
                            s.zoom_level = crate::themes::DEFAULT_ZOOM_LEVEL;
                            s.zoom = 1.0;
                        })
                        .build(k)
                        .key("zoom-reset"),
                )
                .child(step(&icons::ZOOM_IN, "zoom-in", i18n::display("app_menu.zoom_in"), State::zoom_in)),
        );
    }
    popover.build(k, layer)
}

pub(super) fn proxy(s: &State, k: &Kit) -> El {
    let (on, server) = slice::read(s, |sh| (sh.live.proxy_enabled, sh.live.proxy_server.clone()));
    let color = if on { crate::ui::status_color("active") } else { k.c.icon_faint };
    let out = segment(k, "status-proxy", Some(color), i18n::display("status_bar.proxy"))
        .role("button")
        .focusable(true)
        .hover_fill(k.c.hover)
        .on_press(crate::features::login::open_proxy_settings);
    if server.is_empty() { out } else { out.help(server) }
}

fn switch(k: &Kit, key: &'static str, glyph: &'static rune::Icon, label: String, on: bool) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(label.clone())
        .help(label)
        .checked(on)
        .focusable(true)
        .size(24.0, 24.0)
        
        .center()
        .radius(4.0)
        .hover_fill(k.c.hover)
        .child(icon(glyph, 13.0).color(if on { k.c.text_accent } else { k.c.icon_muted }))
}

/// Runs a change on the host and shows why it failed.
pub(super) fn run(
    s: &mut State,
    command: &'static str,
    work: impl FnOnce(&crate::backend::Host) -> Result<(), String> + Send + 'static,
) {
    s.backend.blocking(command, work, |s, result, _tx| {
        if let Err(error) = result {
            s.ui.toasts.error(error);
        }
    });
}

fn do_not_disturb(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let (mode, ends) = slice::read(s, |sh| {
        let state = &sh.live.ancillary["notificationDoNotDisturbState"];
        (
            state["mode"].as_str().unwrap_or("off").to_owned(),
            state["endsAt"].as_str().unwrap_or_default().to_owned(),
        )
    });
    let active = mode != "off";
    let until = chrono::DateTime::parse_from_rfc3339(&ends)
        .ok()
        .map(|at| at.with_timezone(&chrono::Local).format("%H:%M").to_string());
    let label = match until {
        Some(time) if active => {
            i18n::display_with("status_bar.do_not_disturb_until", &[("time", &time)])
        }
        _ if active => i18n::display("status_bar.do_not_disturb_active"),
        _ => i18n::display("status_bar.do_not_disturb"),
    };
    let open = s.ui.is_open("shell-quiet");
    let trigger = switch(k, "status-quiet", if active { &icons::BELL_OFF } else { &icons::BELL }, label, active)
        .on_press(|s: &mut State| s.ui.toggle("shell-quiet"));
    let mut menu = Menu::new("shell-quiet")
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        let item = |key: &str, shown: &str, value: Quiet| {
            MenuItem::new(i18n::display(shown)).checked(mode == key).on_select(
                move |s: &mut State| {
                    s.ui.open = None;
                    run(s, "app__notification_do_not_disturb_mode_set", move |host| {
                        host.set_notification_do_not_disturb_mode(value)
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    });
                },
            )
        };
        menu = menu
            .item(item("oneHour", "status_bar.do_not_disturb_one_hour", Quiet::OneHour))
            .item(item("threeHours", "status_bar.do_not_disturb_three_hours", Quiet::ThreeHours))
            .item(item("untilStopped", "status_bar.do_not_disturb_until_stopped", Quiet::UntilStopped));
        if active {
            menu = menu.separator().item(item("", "status_bar.do_not_disturb_turn_off", Quiet::Off));
        }
    }
    menu.build(k, layer)
}

fn set_isolation(s: &mut State, on: bool) {
    let running = s.store.connection.game_running;
    s.backend.blocking(
        "app__game_isolation_set",
        move |host| host.set_game_isolation_enabled(on).map(|_| ()).map_err(|e| e.to_string()),
        move |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(i18n::display(match (on, running) {
                (true, _) => "game_isolation.toast_on",
                (false, true) => "game_isolation.toast_off_running",
                (false, false) => "game_isolation.toast_off",
            })),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Asks before turning game isolation on or off, saying what it changes.
pub(in crate::shell) fn ask_isolation(s: &mut State) {
    let on = slice::read(s, |sh| sh.live.ancillary["gameIsolationState"]["enabled"] == true);
    let title = if on { "game_isolation.active_title" } else { "game_isolation.confirm_title" };
    let mut detail = vec![i18n::display("game_isolation.summary")];
    if !on {
        for key in ["effect_game_log", "effect_presence", "effect_vr", "effect_automation"] {
            detail.push(format!("• {}", i18n::display(&format!("game_isolation.{key}"))));
        }
        detail.push(i18n::display("game_isolation.unchanged"));
    }
    let action = if on { "game_isolation.turn_off" } else { "game_isolation.confirm" };
    s.ui.confirm = Some(Confirm::new(
        i18n::display(title),
        detail.join("\n"),
        i18n::display(action),
        move |s: &mut State, _tx| set_isolation(s, !on),
    ));
}

pub(super) fn widget_call(
    s: &mut State,
    command: &'static str,
    act: fn(&DesktopWidget) -> vrcx_0_application_core::Result<DesktopWidgetSnapshot>,
) {
    run(s, command, move |host| {
        act(&host.desktop_widget()).map(|_| ()).map_err(|e| e.to_string())
    });
}

/// Chatbox, do not disturb, game isolation, widget and lock.
pub(super) fn toggles(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let (chatbox, doing, isolated, widget) = slice::read(s, |sh| {
        let config = &sh.live.chatbox_config;
        (
            config["enabled"].as_bool(),
            crate::features::tools::chatbox_status_key(&sh.live.chatbox_status),
            sh.live.ancillary["gameIsolationState"]["enabled"] == true,
            sh.live.ancillary["desktopWidgetState"].clone(),
        )
    });
    let mut out = Vec::new();
    if let Some(on) = chatbox {
        let title = i18n::display("view.tools.chatbox.title");
        let state = i18n::display(match (on, doing) {
            (false, _) => "view.tools.chatbox.status.off",
            (true, Some(doing)) => doing,
            (true, None) => "view.tools.chatbox.status.showing",
        });
        out.push(
            switch(k, "status-chatbox", &icons::MESSAGE_SQUARE_TEXT, format!("{title} · {state}"), on)
                .on_press(move |s: &mut State| {
                    run(s, "app__chatbox_enabled_set", move |host| {
                        host.chatbox().set_enabled(!on).map(|_| ()).map_err(|e| e.to_string())
                    });
                })
                .on_secondary_press(|s: &mut State, at, _tx| open_menu(s, slice::Target::Chatbox, at)),
        );
    }
    out.push(do_not_disturb(s, k, layer));
    let supported = current_host_capabilities().game_process_monitor.available;
    let isolation = i18n::display(if isolated {
        "status_bar.game_isolation_active"
    } else {
        "status_bar.game_isolation"
    });
    if supported {
        out.push(
            switch(k, "status-isolation", &icons::SHIELD, isolation, isolated).on_press(ask_isolation),
        );
    }
    out.push(
        switch(k, "status-background", &icons::MINIMIZE2, i18n::display("status_bar.start_background_mode"), false)
            .on_press(|s: &mut State| crate::features::desktop::start_background(s)),
    );
    if widget["supported"] == true {
        let on = widget["enabled"] == true;
        let label = i18n::display(match (on, widget["clickThrough"] == true) {
            (false, _) => "status_bar.desktop_widget_off",
            (true, true) => "status_bar.desktop_widget_click_through",
            (true, false) => "status_bar.desktop_widget_on",
        });
        out.push(
            switch(k, "status-widget", &icons::MONITOR, label, on)
                .on_press(move |s: &mut State| {
                    run(s, "app__desktop_widget_enabled_set", move |host| {
                        host.desktop_widget()
                            .set_enabled(!on)
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    });
                })
                .on_secondary_press(|s: &mut State, at, _tx| open_menu(s, slice::Target::Widget, at)),
        );
    }
    out
}

