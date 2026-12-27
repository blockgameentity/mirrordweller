//! The list as two-line rows, where a phone has no room for the table.

use rune::{El, col, row, spacer, text};
use rune_kit::Kit;

use super::model::Row;
use super::{grid, menu, table, tags};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui;

const HEIGHT: f32 = 60.0;

pub fn list(s: &State, k: &Kit) -> El {
    let kit = k.clone();
    ui::rows(
        "my-avatars-list",
        s.features.avatars.shown.len(),
        HEIGHT,
        |s: &State, at| table::row_at(s, at).map_or_else(String::new, |it| it.id.clone()).into(),
        move |s: &State, at| table::row_at(s, at).map_or_else(rune::el, |it| line(s, &kit, it)),
    )
}

fn line(s: &State, k: &Kit, it: &Row) -> El {
    let (id, name, menu_id) = (it.id.clone(), it.name.clone(), it.id.clone());
    let mut about = vec![grid::platforms(it)];
    if !it.is_public() {
        about.push(i18n::display("dialog.avatar.tags.private"));
    }
    about.retain(|part| !part.is_empty());
    let mut facts = row()
        .w_full()
        .h(18.0)
        .gap(6.0)
        .items_center()
        .clip_rounded(0.0)
        .child(text(about.join(" \u{b7} ")).font(k.ty.small).color(k.c.text_muted).truncate())
        .child(spacer());
    for tag in it.tags.iter().take(2) {
        facts = facts.child(tags::tag_chip(k, &tag.tag, tag.color.as_deref()).max_w(72.0));
    }
    if it.tags.len() > 2 {
        facts = facts.child(text(format!("+{}", it.tags.len() - 2)).font(k.ty.small).color(k.c.text_muted));
    }
    row()
        .role("button")
        .label(name.clone())
        .w_full()
        .h(HEIGHT)
        .px(4.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, Kind::Avatar, &id, &name, tx))
        .on_secondary_press(move |s: &mut State, press, _| menu::open(s, &menu_id, press))
        .child(table::thumbnail(s, k, it, 56.0, 42.0))
        .child(col().grow(1.0).w(0.0).gap(2.0).child(table::title(s, k, it)).child(facts))
        .child(menu::more(k, &it.id, format!("avatar-row-more-{}", it.id)))
}
