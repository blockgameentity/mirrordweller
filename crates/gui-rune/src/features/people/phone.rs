//! A record of the people tables as two lines, for a phone.

use rune::{El, Icon, PointerPress, Tx, col, icon, row, text};
use rune_kit::Kit;

use crate::state::State;

pub const HEIGHT: f32 = 54.0;

pub struct Record {
    /// What a screen reader calls the row.
    pub label: String,
    pub glyph: (&'static Icon, rune::Color),
    pub title: El,
    /// What happened, then when.
    pub about: [String; 2],
    pub action: Option<El>,
}

pub fn line(
    k: &Kit,
    record: Record,
    open: impl Fn(&mut State, &mut Tx) + 'static,
    menu: Option<impl Fn(&mut State, PointerPress) + 'static>,
) -> El {
    let Record { label, glyph: (glyph, color), title, about, action } = record;
    let about = about.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    let out = row()
        .role("button")
        .label(label)
        .w_full()
        .h(HEIGHT)
        .px(4.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(open)
        .child(
            row().size(34.0, 34.0).radius(17.0).fill(k.c.surface_raised).center().child(icon(glyph, 16.0).color(color)),
        )
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(1.0)
                .child(title.w_full())
                .child(text(about).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .children(action);
    match menu {
        Some(menu) => out.on_secondary_press(move |s: &mut State, press, _| menu(s, press)),
        None => out,
    }
}
