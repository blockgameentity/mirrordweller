//! What floats over the page: hover cards, the command palette and suggestions.

use rune::El;
use rune_kit::{Kit, popover};

/// `body` on the same ground as an open menu, so everything that floats looks alike.
#[must_use]
pub fn floating(k: &Kit, body: El, radius: f32) -> El {
    popover::raised(k, body, radius).fill(k.c.layer_01)
}
