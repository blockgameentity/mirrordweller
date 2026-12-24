//! Small pieces the panel repeats.

use rune::{Color, El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::state::State;

pub fn small(
    k: &Kit,
    key: &str,
    label: String,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

pub fn centered(k: &Kit, words: &str, color: Color) -> El {
    row()
        .w_full()
        .justify_center()
        .child(text(words.to_owned()).font(k.ty.ui).color(color).wrap().shrink().min_w(0.0))
}

pub fn note(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()
}

pub fn heading(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(k.ty.small_medium).color(k.c.text_base).wrap().w_full()
}

pub fn tag(k: &Kit, words: &str) -> El {
    row()
        .px(6.0)
        .py(2.0)
        .radius(4.0)
        .fill(k.c.surface_raised)
        .child(text(words.to_owned()).font(k.ty.small).color(k.c.text_muted))
}

/// A label on the left, its value taking the rest.
pub fn fact(k: &Kit, label: &str, value: El) -> El {
    row()
        .w_full()
        .gap(8.0)
        .child(
            col()
                .w(92.0)
                .child(text(label.to_owned()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()),
        )
        .child(col().grow(1.0).min_w(0.0).items_start().child(value))
}

pub fn value(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(k.ty.small).color(k.c.text_base).wrap().w_full()
}

/// A name that opens what it names, flush with the text around them.
pub fn link(
    k: &Kit,
    key: &str,
    label: String,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    crate::ui::text_link(k, key, &label, press)
}

/// Something to do with the avatar, framed like every button.
pub fn action(
    k: &Kit,
    key: &str,
    label: String,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    crate::ui::text_button(k, key, &label, press)
}
