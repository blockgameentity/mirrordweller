//! Whether the last window built had a dialog or a menu over the page. The
//! auto-hidden window stays out while it does.

use std::cell::Cell;

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

/// Told by the shell's view: something was drawn on the overlay layer.
pub fn set_layer_open(open: bool) {
    OPEN.set(open);
}

#[must_use]
pub fn layer_open() -> bool {
    OPEN.get()
}
