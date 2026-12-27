//! The moderations as two-line rows, where a phone has no room for the table.

use rune::{El, text};
use rune_kit::Kit;

use super::{menu, page};
use crate::features::people::{host, phone};
use crate::moderation::{Row, row_key};
use crate::state::State;
use crate::ui;

pub fn list(s: &State, k: &Kit) -> El {
    let kit = k.clone();
    ui::rows(
        "moderation-table",
        s.features.people.moderation.shown.len(),
        phone::HEIGHT,
        |s: &State, at| s.features.people.moderation.row(at).map_or_else(String::new, row_key).into(),
        move |s: &State, at| s.features.people.moderation.row(at).map_or_else(rune::el, |entry| line(s, &kit, entry)),
    )
}

fn line(s: &State, k: &Kit, entry: &Row) -> El {
    let mine = entry.source_user_id == s.store.me();
    let name = page::target_name(entry).to_owned();
    let color = if entry.moderation_type == "block" { k.c.danger.icon } else { k.c.icon_muted };
    // Nearly always it was you; anyone else is worth naming.
    let what = page::type_label(&entry.moderation_type);
    let what = if mine { what } else { format!("{what} \u{b7} {}", page::source_name(entry)) };
    let record = phone::Record {
        label: name.clone(),
        glyph: (page::type_icon(&entry.moderation_type), color),
        title: text(name).font(k.ty.ui_medium).color(k.c.text_base).truncate(),
        about: [what, host::when(&entry.created)],
        action: mine.then(|| page::delete_button(s, k, entry)),
    };
    let (key, menu_key) = (row_key(entry), row_key(entry));
    phone::line(
        k,
        record,
        move |s, tx| page::open_target(s, &key, tx),
        Some(move |s: &mut State, press| menu::open(s, menu_key.clone(), press)),
    )
}
