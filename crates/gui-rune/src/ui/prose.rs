//! What people wrote, and the small actions that belong to it.

use rune::{El, Tx, row, text};
use rune_kit::Kit;

use crate::state::State;

/// Room around the words of a text button, only seen while the pointer is on it.
const BLEED: f32 = 6.0;

/// An action that lines up with the text it belongs to: no frame of its own.
#[must_use]
pub fn text_button(
    k: &Kit,
    key: &str,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .h(24.0)
        .px(BLEED)
        .mx(-BLEED)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_base).truncate())
}

/// Text actions side by side.
#[must_use]
pub fn text_actions(actions: impl IntoIterator<Item = El>) -> El {
    row().w_full().gap(16.0).items_center().flex_wrap().children(actions)
}

/// A name padded with spaces to stand out in VRChat's own lists, without them.
#[must_use]
pub fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text laid out with spaces and empty lines for VRChat's font, without them.
#[must_use]
pub fn tidy(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut gap = false;
    for line in words.lines().map(one_line) {
        if line.is_empty() {
            gap = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push_str(if gap { "\n\n" } else { "\n" });
        }
        gap = false;
        out.push_str(&line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_goes_and_paragraphs_stay() {
        assert_eq!(one_line("  Beta 2.2   [Idle]\u{3000} [rng] "), "Beta 2.2 [Idle] [rng]");
        assert_eq!(tidy("\n   [18+ ONLY]     [Trusted]\n\n\n\n  Rules:\n1. Be kind  \n"), "[18+ ONLY] [Trusted]\n\nRules:\n1. Be kind");
        assert_eq!(tidy(" \n "), "");
    }
}
