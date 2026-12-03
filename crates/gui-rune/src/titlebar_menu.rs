//! The title bar menus' data: the application menu and the help menu, ported
//! from `src/components/layout/AppMenuBar.tsx`.

use crate::state::{Route, State};

/// One entry of a menu: a command, or a separator between groups.
pub(super) enum Entry {
    Item {
        key: &'static str,
        label: &'static str,
        shortcut: Option<&'static str>,
        enabled: bool,
        action: fn(&mut State),
    },
    Label(&'static str),
    Separator,
}

/// The application menu, in the order `AppMenuBar` lists it.
static APP_MENU: &[Entry] = &[
    Entry::Item {
        key: "app_menu.settings",
        label: "app_menu.settings",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.navigate(Route::Settings),
    },
    Entry::Item {
        key: "app.routes.themes",
        label: "app.routes.themes",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.navigate(Route::Themes),
    },
    Entry::Item {
        key: "app_menu.check_updates",
        label: "app_menu.check_updates",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("app_menu.check_updates".to_owned()),
    },
    Entry::Item {
        key: "app_menu.restart",
        label: "app_menu.restart",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("app_menu.restart".to_owned()),
    },
    Entry::Item {
        key: "app_menu.start_background_mode",
        label: "app_menu.start_background_mode",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| {
            s.last_notice = Some("app_menu.start_background_mode".to_owned());
        },
    },
    Entry::Separator,
    Entry::Item {
        key: "app_menu.logout",
        label: "app_menu.logout",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| {
            s.signed_in = false;
            s.route = Route::Login;
        },
    },
    Entry::Item {
        key: "app_menu.quit",
        label: "app_menu.quit",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("app_menu.quit".to_owned()),
    },
];

/// The help menu, including the community group and the about row.
static HELP_MENU: &[Entry] = &[
    Entry::Item {
        key: "nav_menu.changelog",
        label: "nav_menu.changelog",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("nav_menu.changelog".to_owned()),
    },
    Entry::Item {
        key: "app_menu.keyboard_shortcuts",
        label: "app_menu.keyboard_shortcuts",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.shortcuts_open = !s.shortcuts_open,
    },
    Entry::Separator,
    Entry::Item {
        key: "app_menu.send_feedback",
        label: "app_menu.send_feedback",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| {
            s.settings_tab = "feedback".to_owned();
            s.navigate(Route::Settings);
        },
    },
    Entry::Item {
        key: "app_menu.report_issue",
        label: "app_menu.report_issue",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("app_menu.report_issue".to_owned()),
    },
    Entry::Separator,
    Entry::Label("app_menu.community"),
    Entry::Item {
        key: "world.biography.github",
        label: "GitHub",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("GitHub".to_owned()),
    },
    Entry::Item {
        key: "Discord",
        label: "Discord",
        shortcut: None,
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("Discord".to_owned()),
    },
    Entry::Separator,
    Entry::Item {
        key: "app_menu.about",
        label: "app_menu.about",
        shortcut: Some(crate::release::DISPLAY_VERSION),
        enabled: true,
        action: |s: &mut State| s.last_notice = Some("app_menu.about".to_owned()),
    },
];

/// The menu one trigger opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Menu {
    App,
    Help,
}

impl Menu {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::App => "titlebar-menu-app",
            Self::Help => "titlebar-menu-help",
        }
    }

    pub(super) fn entries(self) -> &'static [Entry] {
        match self {
            Self::App => APP_MENU,
            Self::Help => HELP_MENU,
        }
    }
}

pub(super) fn parse(value: &str) -> Option<Menu> {
    match value {
        "app" => Some(Menu::App),
        "help" => Some(Menu::Help),
        _ => None,
    }
}

