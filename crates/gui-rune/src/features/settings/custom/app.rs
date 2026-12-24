//! The app itself: its version, what is new, and ways to end or restart it.

use rune::{El, row};
use rune_kit::Kit;

use crate::features::settings::rows;
use crate::i18n::display;
use crate::state::State;
use crate::ui;

const SOURCE: &str = "https://github.com/blockgameentity/mirrordweller";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";

fn opens(k: &Kit, key: &str, words: &str, dialog: &'static str) -> El {
    rows::button(k, key, &display(words), move |s, _tx| s.ui.open = Some(dialog.to_owned()))
}

fn link(k: &Kit, name: &str, url: &'static str) -> El {
    rows::button(k, name, name, move |s, tx| {
        if let Err(error) = tx.open_url(url) {
            s.ui.toasts.error(error.to_string());
        }
    })
}

fn line(buttons: impl IntoIterator<Item = El>) -> El {
    row().w_full().px(12.0).py(4.0).gap(8.0).flex_wrap().children(buttons)
}

#[must_use]
pub fn card(k: &Kit) -> El {
    let title = format!("{} {}", crate::TITLE, env!("CARGO_PKG_VERSION"));
    let title = crate::release::build_label().map_or(title.clone(), |label| format!("{title} ({label})"));
    let about = line([
        opens(k, "app-updates", "app_menu.check_updates", "maintenance:updater"),
        opens(k, "app-changelog", "nav_menu.changelog", "maintenance:changelog"),
        rows::button(k, "app-shortcuts", &display("app_menu.keyboard_shortcuts"), |s, _tx| {
            s.shortcuts_open = true;
        }),
        opens(k, "app-about", "app_menu.about", "maintenance:notices"),
        link(k, "GitHub", SOURCE),
        link(k, "Discord", DISCORD),
    ]);
    let session = line([
        rows::button(k, "app-background", &display("app_menu.start_background_mode"), |s, _tx| {
            crate::features::desktop::start_background(s);
        }),
        rows::button(k, "app-restart", &display("app_menu.restart"), crate::features::login::restart),
        rows::button(k, "app-logout", &display("app_menu.logout"), |s: &mut State, _tx| {
            crate::features::login::request_sign_out(s);
        }),
        rows::button(k, "app-quit", &display("app_menu.quit"), |s: &mut State, tx| {
            if crate::features::maintenance::may_exit(s) {
                tx.quit();
            }
        }),
    ]);
    ui::section(k, &title, vec![about, session])
}
