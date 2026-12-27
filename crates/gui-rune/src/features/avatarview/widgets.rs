//! Small pieces the panel repeats.

use rune::{Color, El, Tx, row, text};
use rune_kit::Kit;

use crate::state::State;

pub use crate::ui::detail::row_button as small;
pub use crate::ui::tag;

pub fn centered(k: &Kit, words: &str, color: Color) -> El {
    row()
        .w_full()
        .justify_center()
        .child(text(words.to_owned()).font(k.ty.ui).color(color).wrap_anywhere().shrink().min_w(0.0))
}

pub fn note(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
}

pub fn heading(k: &Kit, words: &str) -> El {
    crate::ui::heading(k, words)
}

/// A label on the left, its value taking the rest.
pub use crate::ui::fact;

pub fn value(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_base).wrap_anywhere().w_full()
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
