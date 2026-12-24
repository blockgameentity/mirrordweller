//! What people wrote, and the small actions that belong to it.

use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::state::State;

/// An action beside a text, framed so that it reads as a button.
#[must_use]
pub fn text_button(
    k: &Kit,
    key: &str,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let button = Button::new(label.to_owned())
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned());
    super::motion::press(button)
}

/// Room around the words of a link, only seen while the pointer is on it.
const BLEED: f32 = 6.0;

/// A name that opens who or what it names, in line with the text around it. Anything
/// that does something is a [`text_button`].
#[must_use]
pub fn text_link(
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
        // It stands on the line of the words beside it.
        .my(-4.0)
        .gap(2.0)
        .px(BLEED)
        .mx(-BLEED)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_base).truncate().shrink().min_w(0.0))
        .child(rune::icon(&super::icons::CHEVRON_RIGHT, 12.0).color(k.c.icon_muted))
}

/// Text actions side by side.
#[must_use]
pub fn text_actions(actions: impl IntoIterator<Item = El>) -> El {
    row().w_full().gap(6.0).items_center().flex_wrap().children(actions)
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
