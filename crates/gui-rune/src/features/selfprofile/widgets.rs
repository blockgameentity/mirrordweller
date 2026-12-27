//! Small pieces the two dialogs share.

use rune::{El, Pixels, SurfaceFit, TextEdit, Tx, col, el, row, spacer, text};
use rune_kit::{Kit, Switch};

use crate::state::State;
use crate::ui::icons;

/// Cuts a field back to `limit` characters.
pub(super) fn limit(edit: &mut TextEdit, limit: usize) {
    if edit.text.chars().count() > limit {
        let kept: String = edit.text.chars().take(limit).collect();
        edit.replace_text(kept);
    }
}

pub(super) fn counter(k: &Kit, count: usize, limit: usize) -> El {
    let color = if count > limit { k.c.danger.fg } else { k.c.text_faint };
    row()
        .w_full()
        .child(spacer())
        .child(text(format!("{count}/{limit}")).font(k.ty.small).color(color))
}

pub(super) fn note(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
}

/// A named part of a dialog, with something at the far end of its heading.
pub(super) fn block(k: &Kit, title: &str, aside: Option<El>, content: El) -> El {
    let heading = row()
        .w_full()
        .min_h(24.0)
        .gap(8.0)
        .items_center()
        .child(text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(spacer())
        .children(aside);
    col().w_full().gap(6.0).child(heading).child(content)
}

/// The line of buttons under a dialog's contents.
pub(super) fn footer(k: &Kit, buttons: El) -> El {
    col()
        .w_full()
        .pt(12.0)
        .child(el().w_full().h(1.0).fill(k.c.border_muted))
        .child(row().w_full().px(16.0).py(12.0).child(spacer()).child(buttons))
}

/// A setting with its switch.
pub(super) fn toggle(
    k: &Kit,
    key: &str,
    label: &str,
    on: bool,
    busy: bool,
    flip: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .w_full()
        .min_h(34.0)
        .gap(8.0)
        .items_center()
        .child(
            text(label.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap().grow(1.0).w(0.0).min_w(0.0),
        )
        .child(
            Switch::new(on)
                .label(label.to_owned())
                .hide_label()
                .disabled(busy)
                .on_toggle_tx(flip)
                .build(k)
                .key(key.to_owned()),
        )
}

/// What a picture tile shows and does.
pub(super) struct Tile {
    pub key: String,
    pub label: String,
    /// Drawn under the picture; otherwise the label only names it.
    pub caption: bool,
    pub pixels: Option<Pixels>,
    pub swatch: Option<[rune::Color; 2]>,
    pub current: bool,
    pub locked: bool,
    pub height: f32,
}

impl Tile {
    pub(super) fn new(key: impl Into<String>, label: impl Into<String>, height: f32) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            caption: false,
            pixels: None,
            swatch: None,
            current: false,
            locked: false,
            height,
        }
    }

    pub(super) fn build(
        self,
        k: &Kit,
        press: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> El {
        let h = self.height;
        let mut face = el().w_full().h(h).radius(k.radius.sm).fill(k.c.surface_raised);
        if let Some([top, bottom]) = self.swatch {
            face = col()
                .w_full()
                .h(h)
                .clip_rounded(k.radius.sm)
                .child(el().w_full().h(h / 2.0).fill(top))
                .child(el().w_full().h(h / 2.0).fill(bottom));
        }
        if let Some(pixels) = &self.pixels {
            face = face.pixels_fit(pixels, SurfaceFit::Fill).clip_rounded(k.radius.sm);
        }
        let border = if self.current { k.c.icon_accent } else { k.c.border_muted };
        let mark = if self.current {
            Some(&icons::CHECK)
        } else if self.locked {
            Some(&icons::LOCK)
        } else {
            None
        };
        let mark = mark.map(|picture| {
            let disc = el()
                .size(18.0, 18.0)
                .radius(9.0)
                .fill(k.c.layer_01)
                .center()
                .child(rune::icon(picture, 12.0).color(k.c.text_base));
            row().absolute(0.0, 0.0).w_full().padding(4.0).justify_end().child(disc)
        });
        let frame = el()
            .w_full()
            .h(h + 4.0)
            .padding(1.0)
            .radius(k.radius.sm + 2.0)
            .border(1.0, border)
            .child(el().w_full().h(h).child(face.opacity(if self.locked { 0.45 } else { 1.0 })).children(mark));
        let mut tile = col()
            .key(self.key)
            .role("button")
            .label(self.label.clone())
            .checked(self.current)
            .grow(1.0)
            .w(0.0)
            .min_w(0.0)
            .gap(2.0)
            .items_center()
            .child(frame);
        if self.caption {
            tile = tile.child(
                text(self.label)
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .truncate()
                    .w_full()
                    .align(rune::Align::Center),
            );
        }
        if self.locked || self.current {
            tile
        } else {
            tile.hover_fill(k.c.hover).on_press_tx(press)
        }
    }
}

/// The shape of a set of tiles: how many stand in a line, on a phone and elsewhere, and how
/// tall one is in each. They share the width.
#[derive(Clone, Copy)]
pub(super) struct Shape {
    pub phone: (usize, f32),
    pub wide: (usize, f32),
}

impl Shape {
    fn now(self) -> (usize, f32) {
        if crate::ui::phone() { self.phone } else { self.wide }
    }

    pub(super) fn height(self) -> f32 {
        self.now().1
    }
}

/// Tiles in lines that reach from side to side.
pub(super) fn grid(shape: Shape, tiles: Vec<El>) -> El {
    let across = shape.now().0;
    let blanks = (across - tiles.len() % across) % across;
    let mut all = tiles.into_iter().chain((0..blanks).map(|at| el().key(format!("blank-{at}")).grow(1.0).w(0.0)));
    let mut out = col().w_full().gap(8.0);
    loop {
        let line: Vec<El> = all.by_ref().take(across).collect();
        if line.is_empty() {
            return out;
        }
        out = out.child(row().w_full().gap(8.0).items_start().children(line));
    }
}

/// A small square picture, or `fallback` while there is none to draw.
pub(super) fn face(
    k: &Kit,
    size: f32,
    pixels: Option<Pixels>,
    fit: SurfaceFit,
    fallback: &'static rune::Icon,
) -> El {
    let face = el().size(size, size).radius(k.radius.sm).fill(k.c.surface_raised);
    match pixels {
        Some(pixels) => face.pixels_fit(&pixels, fit),
        None => face
            .border(1.0, k.c.border_muted)
            .center()
            .child(rune::icon(fallback, size / 2.0).color(k.c.text_faint)),
    }
}
