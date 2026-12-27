//! The avatar as VRChat sent it.

use rune::{El, col, text};
use rune_kit::Kit;

use super::model::Avatar;
use super::widgets::{note, small};
use crate::i18n;

const LINES: usize = 2000;

pub fn view(k: &Kit, avatar: &Avatar) -> El {
    let pretty = serde_json::to_string_pretty(&avatar.raw).unwrap_or_default();
    let cut = pretty.lines().count() > LINES;
    let shown: String = pretty.lines().take(LINES).collect::<Vec<_>>().join("\n");
    let mut body = col().key("avatar-json").w_full().gap(4.0).items_start().child(small(
        k,
        "avatar-json-copy",
        i18n::display("common.actions.copy"),
        move |_, tx| tx.copy(pretty.clone()),
    ));
    if cut {
        body = body.child(note(k, &i18n::t("ui.worldview.json_cut", "Shortened here. Copy gets all of it.")));
    }
    body.child(text(shown).font(k.ty.mono).color(k.c.text_muted).wrap_anywhere().w_full())
}
