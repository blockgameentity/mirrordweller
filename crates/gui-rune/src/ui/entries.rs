//! A list somebody types line by line, such as links: each line has its own way out,
//! and a last button adds one.

use rune::{El, Tx, row};
use rune_kit::{Button, ButtonVariant, Kit};

use super::{icon_button, icons};
use crate::state::State;

/// One line of the list: `field`, and taking it away.
#[must_use]
pub fn entry(k: &Kit, key: impl Into<String>, field: El, remove: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(field.grow(1.0).w(0.0))
        .child(icon_button(k, key, &icons::X, remove, false, press))
}

/// The button under the list. It is as wide as its words, not as the list.
#[must_use]
pub fn add_entry(k: &Kit, key: &str, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row().child(
        Button::new(label.to_owned())
            .icon(&icons::PLUS)
            .variant(ButtonVariant::Neutral)
            .on_press_tx(press)
            .build(k)
            .key(key.to_owned()),
    )
}
