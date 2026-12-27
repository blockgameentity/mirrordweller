//! `Dialog` leaves its body unpadded and at a fixed height; these dialogs pad
//! theirs, fit it, and scroll it when the window is short.

use rune::{El, ScrollSpec, col};

pub(crate) fn body(content: El) -> El {
    col()
        .key("dialog-scroll")
        .w_full()
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        // The room at the top is for the outline of a field that stands first.
        .child(col().w_full().px(16.0).pt(2.0).pb(16.0).child(content))
}
