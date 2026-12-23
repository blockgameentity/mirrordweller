//! The macOS menu bar. Edit and Window are Rune's standard menus, and Quit is the one
//! it puts in the app menu; the rest is what the React app added. Rune's menu bar
//! exists on macOS only, so elsewhere nothing here is installed.

use rune::{App, Label, MenuItem, Tx};
use vrcx_0_i18n::ShellKey as Key;

use super::{mode, window};
use crate::state::{Route, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    About,
    Settings,
    CheckUpdates,
    Restart,
    Background,
    Logout,
    Notifications,
    QuickSearch,
    DirectAccess,
    ToggleNav,
    ToggleFriends,
    CustomNavigation,
    Themes,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    Tools,
    Changelog,
    Shortcuts,
    Feedback,
    ReportIssue,
    Github,
    Discord,
}

impl Action {
    /// Whether it works before sign-in.
    fn public(self) -> bool {
        matches!(
            self,
            Self::Restart
                | Self::Github
                | Self::ReportIssue
                | Self::Discord
                | Self::Changelog
                | Self::Shortcuts
                | Self::About
        )
    }

    /// Whether it needs more room than the sidebar window has.
    fn full_window(self) -> bool {
        matches!(
            self,
            Self::Settings
                | Self::Feedback
                | Self::CheckUpdates
                | Self::Notifications
                | Self::ToggleNav
                | Self::ToggleFriends
                | Self::CustomNavigation
                | Self::Themes
                | Self::Tools
                | Self::Shortcuts
                | Self::About
        )
    }

    fn link(self) -> Option<&'static str> {
        match self {
            Self::Changelog => Some("releases"),
            Self::ReportIssue => Some("issues"),
            Self::Github => Some("github"),
            Self::Discord => Some("discord"),
            _ => None,
        }
    }
}

/// `None` is a separator.
type Row = Option<(Action, String)>;

/// The menus in order, each with its title; `None` is the application menu.
fn layout(language: &str) -> Vec<(Option<String>, Vec<Row>)> {
    let text = |key| vrcx_0_i18n::text(language, key);
    let item = |action, key| Some((action, text(key)));
    let app = vec![
        item(Action::About, Key::NativeShellMenuAppAbout),
        item(Action::Settings, Key::NativeShellMenuAppSettings),
        item(Action::CheckUpdates, Key::NativeShellMenuAppCheckUpdates),
        item(Action::Restart, Key::NativeShellMenuAppRestart),
        item(Action::Background, Key::NativeShellMenuAppStartBackgroundMode),
        None,
        item(Action::Logout, Key::NativeShellMenuAppLogout),
    ];
    let view = vec![
        item(Action::Notifications, Key::NativeShellMenuViewNotificationCenter),
        item(Action::QuickSearch, Key::NativeShellMenuViewQuickSearch),
        item(Action::DirectAccess, Key::NativeShellMenuViewDirectAccess),
        None,
        item(Action::ToggleNav, Key::NativeShellMenuViewToggleNav),
        item(Action::ToggleFriends, Key::NativeShellMenuViewToggleFriendsSidebar),
        item(Action::CustomNavigation, Key::NativeShellMenuViewCustomNav),
        item(Action::Themes, Key::NativeShellMenuViewThemes),
        None,
        item(Action::ZoomIn, Key::NativeShellMenuViewZoomIn),
        item(Action::ZoomOut, Key::NativeShellMenuViewZoomOut),
        item(Action::ResetZoom, Key::NativeShellMenuViewResetZoom),
    ];
    let tools = vec![item(Action::Tools, Key::NativeShellMenuToolsAllTools)];
    let help = vec![
        item(Action::Changelog, Key::NativeShellMenuHelpChangelog),
        item(Action::Shortcuts, Key::NativeShellMenuHelpKeyboardShortcuts),
        None,
        item(Action::Feedback, Key::NativeShellMenuHelpSendFeedback),
        item(Action::ReportIssue, Key::NativeShellMenuHelpReportIssue),
        None,
        Some((Action::Github, "GitHub".to_owned())),
        Some((Action::Discord, "Discord".to_owned())),
    ];
    vec![
        (None, app),
        (Some(text(Key::NativeShellMenuViewTitle)), view),
        (Some(text(Key::NativeShellMenuToolsTitle)), tools),
        (Some(text(Key::NativeShellMenuHelpTitle)), help),
    ]
}

pub fn items(language: &str) -> Vec<MenuItem<State>> {
    let mut items = Vec::new();
    for (menu, rows) in layout(language) {
        for row in rows {
            let item = match row {
                None => MenuItem::separator(),
                Some((action, title)) => {
                    let run = move |s: &mut State, tx: &mut Tx| perform(s, action, tx);
                    let id = format!("{action:?}");
                    // Takes the place of the About item the system would add.
                    if action == Action::About {
                        MenuItem::about(title, |s, tx| perform(s, Action::About, tx)).id(id)
                    } else {
                        MenuItem::with_action(title, run).id(id)
                    }
                }
            };
            items.push(match &menu {
                Some(menu) => item.menu(menu.clone()),
                None => item,
            });
        }
    }
    items
}

/// Names what Rune itself puts in the menu bar.
fn name_standard_items(language: String) {
    rune::set_labels(move |label| {
        let key = match label {
            Label::Menu("Edit") => Key::NativeShellMenuEditTitle,
            Label::Menu("Window") => Key::NativeShellMenuWindowTitle,
            Label::Undo => Key::NativeShellMenuEditUndo,
            Label::Redo => Key::NativeShellMenuEditRedo,
            Label::Cut => Key::NativeShellMenuEditCut,
            Label::Copy => Key::NativeShellMenuEditCopy,
            Label::Paste => Key::NativeShellMenuEditPaste,
            Label::SelectAll => Key::NativeShellMenuEditSelectAll,
            Label::Minimize => Key::NativeShellMenuWindowMinimize,
            Label::Close => Key::NativeShellMenuWindowClose,
            Label::Quit(_) => Key::NativeShellMenuAppQuit,
            _ => return crate::ui::rune_words::words(label),
        };
        Some(vrcx_0_i18n::text(&language, key))
    });
}

/// Rebuilds the menu after the app's language changed.
pub fn sync(s: &State) {
    thread_local! {
        static BUILT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    }
    let (true, Some(host)) = (cfg!(target_os = "macos"), s.backend.host()) else {
        return;
    };
    let language = mode::language(host);
    if BUILT.with_borrow(|built| *built == language) {
        return;
    }
    name_standard_items(language.clone());
    if let Err(error) = host.app().set_menu(items(&language)) {
        tracing::warn!(%error, "could not rebuild the menu bar");
    }
    BUILT.set(language);
}

pub fn configure(mut app: App<State>, language: &str) -> App<State> {
    if cfg!(target_os = "macos") {
        name_standard_items(language.to_owned());
        app = app.standard_menus();
        for item in items(language) {
            app = app.menu_item(item);
        }
    }
    app
}

fn perform(s: &mut State, action: Action, tx: &mut Tx) {
    if !action.public() && !s.signed_in {
        return;
    }
    // A locked window shows nothing to act on.
    if s.privacy_lock.phase.covering() && action.link().is_none() && action != Action::Restart {
        return;
    }
    mode::show(s, tx);
    if action.full_window() && s.window_sidebar_mode {
        s.window_sidebar_mode = false;
        window::sync(s, tx);
    }
    if let Some(name) = action.link() {
        if let Some(url) = crate::links::link(name) {
            if let Err(error) = tx.open_url(&url) {
                s.ui.toasts.error(error.to_string());
            }
        }
        return;
    }
    let dialog = |s: &mut State, name: &str| s.ui.open = Some(name.to_owned());
    match action {
        Action::About => dialog(s, "maintenance:notices"),
        Action::Settings => crate::shell::go(s, Route::Settings, tx),
        Action::CheckUpdates => dialog(s, "maintenance:updater"),
        Action::Restart => {
            if crate::features::maintenance::may_exit(s) {
                crate::features::login::restart(s, tx);
            }
        }
        Action::Background => mode::start_background(s),
        Action::Logout => crate::features::login::request_sign_out(s),
        Action::Notifications => crate::shell::go(s, Route::Notification, tx),
        // Both open the one search panel, as their shortcuts do.
        Action::QuickSearch | Action::DirectAccess => {
            if !s.quick_search_open {
                s.toggle_quick_search();
            }
        }
        Action::ToggleNav => s.nav_collapsed = !s.nav_collapsed,
        Action::ToggleFriends => crate::shell::toggle_friends_panel(s),
        Action::CustomNavigation => crate::shell::open_navigation(s),
        Action::Themes => crate::shell::go(s, Route::Themes, tx),
        Action::ZoomIn => s.zoom_in(),
        Action::ZoomOut => s.zoom_out(),
        Action::ResetZoom => {
            s.zoom_level = crate::themes::DEFAULT_ZOOM_LEVEL;
            s.zoom = 1.0;
        }
        Action::Tools => crate::shell::go(s, Route::Tools, tx),
        Action::Shortcuts => s.shortcuts_open = true,
        Action::Feedback => {
            crate::shell::go(s, Route::Settings, tx);
            crate::features::settings::open_tab(s, "feedback", tx);
        }
        Action::Changelog | Action::ReportIssue | Action::Github | Action::Discord => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_a_label_and_an_id_of_its_own() {
        let layout = layout("ja");
        let rows: Vec<_> = layout.iter().flat_map(|(_, rows)| rows).flatten().collect();
        assert_eq!(rows.len(), 23);
        assert!(rows.iter().all(|(_, title)| !title.is_empty()));
        let ids: std::collections::HashSet<_> =
            rows.iter().map(|(action, _)| format!("{action:?}")).collect();
        assert_eq!(ids.len(), rows.len());
        assert_eq!(items("en").len(), rows.len() + 5);
    }

    #[test]
    fn only_harmless_items_work_before_sign_in() {
        let (mut s, mut tx) = (State::default(), Tx::default());
        s.signed_in = false;
        perform(&mut s, Action::QuickSearch, &mut tx);
        assert!(!s.quick_search_open);
        perform(&mut s, Action::Shortcuts, &mut tx);
        assert!(s.shortcuts_open);
    }
}
