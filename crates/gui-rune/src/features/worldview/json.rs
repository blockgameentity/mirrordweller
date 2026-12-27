//! The world as VRChat sent it.

use rune::{El, col, row, text};
use rune_kit::Kit;

use super::model::World;
use super::widgets::{note, small};
use crate::i18n;
use crate::state::State;

const LINES: usize = 4000;

pub fn view(k: &Kit, world: &World) -> El {
    let pretty = serde_json::to_string_pretty(&world.raw).unwrap_or_default();
    let cut = pretty.lines().count() > LINES;
    let shown: String = if cut {
        pretty.lines().take(LINES).collect::<Vec<_>>().join("\n")
    } else {
        pretty.clone()
    };
    let mut body = col().key("world-json").w_full().gap(4.0).child(row().child(small(
        k,
        "world-json-copy",
        i18n::display("common.actions.copy"),
        move |s: &mut State, tx| super::actions::copy(s, tx, &pretty, "common.actions.copied"),
    )));
    if cut {
        body = body.child(note(k, &i18n::t("ui.worldview.json_cut", "Shortened here. Copy gets all of it.")));
    }
    body.child(text(shown).font(k.ty.mono).color(k.c.text_muted).wrap_anywhere().w_full())
}
