//! The app itself: its version, what is new, and ways to end or restart it.

use rune::El;
use rune_kit::{Kit, Menu, MenuItem};

use crate::features::settings::rows;
use crate::i18n::{self, display};
use crate::state::State;
use crate::ui::{self, icons};

const SOURCE: &str = "https://github.com/blockgameentity/mirrordweller";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";

fn opens(k: &Kit, key: &str, words: &str, dialog: &'static str) -> El {
    rows::button(k, key, &display(words), move |s, _tx| s.ui.open = Some(dialog.to_owned()))
}

fn link(name: &str, url: &'static str) -> MenuItem {
    MenuItem::new(name).key(name).icon(&icons::EXTERNAL_LINK).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        if let Err(error) = tx.open_url(url) {
            s.ui.toasts.error(error.to_string());
        }
    })
}

/// The "…" at the end of a row and what it opens.
fn more(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, items: impl IntoIterator<Item = MenuItem>) -> El {
    let mut menu = Menu::new(key.to_owned())
        .trigger(ui::more_button(k, format!("{key}-button"), key))
        .open(s.ui.is_open(key))
        .on_close(|s: &mut State| s.ui.open = None);
    for item in items {
        menu = menu.item(item);
    }
    menu.build(k, layer)
}

#[must_use]
pub fn card(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let title = format!("{} {}", crate::TITLE, env!("CARGO_PKG_VERSION"));
    let title = crate::release::build_label().map_or(title.clone(), |label| format!("{title} ({label})"));
    // A phone has no room for a second button, and no keyboard.
    let phone = ui::phone();
    let first = if phone {
        MenuItem::new(display("nav_menu.changelog"))
            .key("app-changelog")
            .icon(&icons::HISTORY)
            .on_select(|s: &mut State| s.ui.open = Some("maintenance:changelog".to_owned()))
    } else {
        MenuItem::new(display("app_menu.keyboard_shortcuts")).key("app-shortcuts").icon(&icons::KEYBOARD).on_select(
            |s: &mut State| {
                s.ui.open = None;
                s.shortcuts_open = true;
            },
        )
    };
    let about = [
        first,
        MenuItem::new(display("app_menu.about"))
            .key("app-about")
            .icon(&icons::INFO)
            .on_select(|s: &mut State| s.ui.open = Some("maintenance:notices".to_owned())),
        link("GitHub", SOURCE),
        link("Discord", DISCORD),
    ];
    let mut version = vec![opens(k, "app-updates", "app_menu.check_updates", "maintenance:updater")];
    if !phone {
        version.push(opens(k, "app-changelog", "nav_menu.changelog", "maintenance:changelog"));
    }
    version.push(more(s, k, layer, "app-more", about));
    let version = rows::controls(version);
    let ends = [
        MenuItem::new(display("app_menu.start_background_mode")).key("app-background").icon(&icons::MINIMIZE2).on_select(
            |s: &mut State| {
                s.ui.open = None;
                crate::features::desktop::start_background(s);
            },
        ),
        MenuItem::new(display("app_menu.quit")).key("app-quit").icon(&icons::POWER).on_select_tx(|s: &mut State, tx| {
            s.ui.open = None;
            if crate::features::maintenance::may_exit(s) {
                tx.quit();
            }
        }),
    ];
    let session = rows::controls([
        rows::button(k, "app-restart", &display("app_menu.restart"), crate::features::login::restart),
        rows::button(k, "app-logout", &display("app_menu.logout"), |s: &mut State, _tx| {
            crate::features::login::request_sign_out(s);
        }),
        more(s, k, layer, "app-ends", ends),
    ]);
    rows::card(
        k,
        &i18n::t("ui.settings.app", "App"),
        vec![
            rows::line(k, s, "app.version", &title, None, version),
            rows::line(k, s, "app.session", &i18n::t("ui.settings.session", "Session"), None, session),
        ],
    )
}
