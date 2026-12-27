//! What stands under the sign-in card: why to sign in, bringing data over, and where to ask.

use rune::{El, col, row, text};
use rune_kit::Kit;

use super::page::open_link;
use super::transfer;
use crate::i18n;
use crate::state::State;
use crate::ui::{motion, text_link};

const GITHUB: &str = "https://github.com/blockgameentity/mirrordweller";
const DISCORD: &str = "https://discord.gg/fehKP3SVPN";
const MIGRATION_KEY: &str = "view.settings.advanced.advanced.database_cleanup.legacy_migration";
const LINES: [&str; 4] = ["account_data", "password_destination", "local_storage", "open_source"];

/// Why an account is asked for, opened on demand.
pub(super) fn explainer(s: &State, k: &Kit) -> El {
    let open = s.features.login.explainer;
    let title = i18n::display("view.login.account_explainer.title");
    let toggle = row()
        .key("login-explainer")
        .role("button")
        .label(title.clone())
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(|s: &mut State| s.features.login.explainer = !s.features.login.explainer)
        .child(motion::chevron(open, 14.0, k.c.icon_muted))
        .child(text(title).font(k.ty.small_medium).color(k.c.text_base));
    let lines = LINES.iter().map(|key| {
        let line = i18n::display(&format!("view.login.account_explainer.{key}"));
        let words = text(line).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().grow(1.0).w(0.0);
        row()
            .w_full()
            .gap(6.0)
            .child(text("•").font(k.ty.small).color(k.c.text_muted))
            .child(words)
    });
    col().key("login-why").w_full().items_center().gap(4.0).child(toggle).children(open.then(|| {
        col()
            .w_full()
            .gap(4.0)
            .padding(12.0)
            .radius(8.0)
            .border(1.0, k.c.border_muted)
            .children(lines)
    }))
}

pub(super) fn footer(s: &State, k: &Kit) -> El {
    let migrate = (!s.features.login.busy()).then(|| {
        text_link(k, "login-migrate", &i18n::display(MIGRATION_KEY), |s, _tx| {
            transfer::check_migration(s);
        })
    });
    let links = row()
        .w_full()
        .flex_wrap()
        .justify_center()
        .items_center()
        .gap(20.0)
        .children(migrate)
        .child(text_link(k, "login-github", "GitHub", |s, tx| open_link(s, GITHUB, tx)))
        .child(text_link(k, "login-discord", "Discord", |s, tx| open_link(s, DISCORD, tx)));
    let unofficial =
        text(i18n::display("view.login.unofficial")).font(crate::ui::small_print(k)).color(k.c.text_faint).wrap();
    col()
        .key("login-foot")
        .w_full()
        .items_center()
        .gap(12.0)
        .pt(4.0)
        .child(links)
        .child(unofficial)
}
