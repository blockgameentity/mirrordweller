//! What the tray menu offers and what its items do. Tray menus here are flat, so the
//! Tauri submenus are listed in place under their own titles.

use std::sync::atomic::{AtomicBool, Ordering};

use rune::Tx;
use vrcx_0_application::profile::CommunityThemeConfigureInput;
use vrcx_0_host_desktop::host_capabilities::{HostCapability, is_host_capability_available};
use vrcx_0_i18n::{DesktopWidgetKey, ShellKey, text};
use vrcx_0_runtime_host_desktop::notification::NotificationDoNotDisturbMode as Quiet;

use super::{isolation, mode, window};
use crate::backend::Host;
use crate::state::State;

/// Whether the realtime connection is down, as the runtime last said.
pub static RECONNECTING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Entry {
    Separator,
    Item {
        id: &'static str,
        label: String,
        checked: Option<bool>,
        enabled: bool,
    },
}

fn item(id: &'static str, label: String) -> Entry {
    Entry::Item {
        id,
        label,
        checked: None,
        enabled: true,
    }
}

fn check(id: &'static str, label: String, on: bool) -> Entry {
    Entry::Item {
        id,
        label,
        checked: Some(on),
        enabled: true,
    }
}

fn heading(id: &'static str, label: String) -> Entry {
    Entry::Item {
        id,
        label,
        checked: None,
        enabled: false,
    }
}

pub fn tooltip(host: &Host, unseen: bool) -> String {
    let mut tooltip = String::from(crate::TITLE);
    if unseen {
        tooltip.push_str(" (new notification)");
    }
    if RECONNECTING.load(Ordering::Relaxed) {
        tooltip.push_str(" — ");
        tooltip.push_str(&text(
            &mode::language(host),
            ShellKey::NativeShellTrayRealtimeReconnecting,
        ));
    }
    tooltip
}

pub fn entries(s: &State, host: &Host) -> Vec<Entry> {
    let language = mode::language(host);
    let shell = |key| text(&language, key);
    let lock = host.privacy_lock().snapshot();
    let background = mode::is_background(host);
    let mut menu = vec![item("open", shell(ShellKey::NativeShellTrayOpen))];
    menu.push(check(
        "background",
        shell(ShellKey::NativeShellTrayBackgroundMode),
        background,
    ));
    let exit = item("exit", shell(ShellKey::NativeShellTrayExit));
    if lock.locked {
        menu.extend([Entry::Separator, exit]);
        return menu;
    }
    if !lock.user_id.is_empty() {
        menu.push(item("lock", shell(ShellKey::NativeShellTrayLock)));
    }
    menu.push(Entry::Item {
        id: "sidebar",
        label: shell(ShellKey::NativeShellTraySidebarMode),
        checked: Some(s.window_sidebar_mode),
        enabled: !background,
    });

    let quiet = host.notification_do_not_disturb_snapshot().mode;
    menu.extend([
        Entry::Separator,
        heading("quiet", shell(ShellKey::NativeShellTrayDoNotDisturb)),
        check(
            "quiet-1h",
            shell(ShellKey::NativeShellTrayDoNotDisturbOneHour),
            quiet == Quiet::OneHour,
        ),
        check(
            "quiet-3h",
            shell(ShellKey::NativeShellTrayDoNotDisturbThreeHours),
            quiet == Quiet::ThreeHours,
        ),
        check(
            "quiet-on",
            shell(ShellKey::NativeShellTrayDoNotDisturbUntilStopped),
            quiet == Quiet::UntilStopped,
        ),
        Entry::Item {
            id: "quiet-off",
            label: shell(ShellKey::NativeShellTrayDoNotDisturbTurnOff),
            checked: None,
            enabled: quiet != Quiet::Off,
        },
        Entry::Separator,
    ]);

    if is_host_capability_available(HostCapability::GameProcessMonitor) {
        menu.push(check(
            "isolation",
            shell(ShellKey::NativeShellTrayGameIsolation),
            host.game_isolation_snapshot().enabled,
        ));
    }

    let widget = host.desktop_widget().snapshot();
    if widget.supported {
        let label = |key| text(&language, key);
        menu.push(heading("widget", label(DesktopWidgetKey::DesktopWidgetTitle)));
        if widget.enabled {
            menu.extend([
                item("widget-show", label(DesktopWidgetKey::DesktopWidgetTrayShow)),
                check(
                    "widget-pin",
                    label(DesktopWidgetKey::DesktopWidgetMenuPin),
                    widget.pinned,
                ),
                check(
                    "widget-through",
                    label(DesktopWidgetKey::DesktopWidgetMenuClickThrough),
                    widget.click_through,
                ),
                item("widget-off", label(DesktopWidgetKey::DesktopWidgetMenuClose)),
            ]);
        } else {
            menu.push(item("widget-on", label(DesktopWidgetKey::DesktopWidgetTrayTurnOn)));
        }
    }

    if host.config_bool("communityThemeEnabled", false) {
        menu.push(item("theme-off", shell(ShellKey::NativeShellTrayDisableTheme)));
    }
    menu.extend([Entry::Separator, exit]);
    menu
}

pub fn pick(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(host) = s.backend.host().cloned() else {
        return;
    };
    match id {
        "open" => mode::show(s, tx),
        "exit" if crate::features::maintenance::may_exit(s) => {
            host.app().hide();
            tx.quit();
        }
        // Refused: bring the window up with the reason.
        "exit" => mode::show(s, tx),
        "background" if mode::is_background(&host) && !host.app().is_visible() => mode::show(s, tx),
        "background" => {
            mode::cancel_delay();
            host.app().hide();
            mode::start_background(s);
        }
        "lock" => {
            // Without a password this opens the dialog that sets one, which needs the window.
            if !host.privacy_lock().snapshot().has_password {
                mode::show(s, tx);
            }
            crate::features::lock::request(s, tx);
        }
        "sidebar" => {
            mode::show(s, tx);
            window::toggle_sidebar(s);
        }
        "quiet-1h" => set_quiet(s, Quiet::OneHour),
        "quiet-3h" => set_quiet(s, Quiet::ThreeHours),
        "quiet-on" => set_quiet(s, Quiet::UntilStopped),
        "quiet-off" => set_quiet(s, Quiet::Off),
        "isolation" => isolation::toggle(s, tx),
        "theme-off" => {
            crate::features::themes::stop_preview(s);
            s.backend.send("app__community_theme_configure", |host| async move {
                host.configure_community_theme(CommunityThemeConfigureInput::Disable)
                    .await
            });
        }
        "widget-on" | "widget-off" | "widget-show" | "widget-pin" | "widget-through" => {
            widget(s, id);
        }
        _ => {}
    }
}

fn set_quiet(s: &State, quiet: Quiet) {
    s.backend.send("app__notification_do_not_disturb_set", move |host| async move {
        host.set_notification_do_not_disturb_mode(quiet)
    });
}

fn widget(s: &State, id: &str) {
    let id = id.to_string();
    s.backend.send("app__desktop_widget_tray", move |host| async move {
        let widget = host.desktop_widget();
        match id.as_str() {
            "widget-on" => widget.set_enabled(true),
            "widget-off" => widget.set_enabled(false),
            "widget-pin" => widget.toggle_pinned(),
            "widget-through" => widget.toggle_click_through(),
            _ => {
                widget.bring_to_front();
                Ok(widget.snapshot())
            }
        }
    });
}
