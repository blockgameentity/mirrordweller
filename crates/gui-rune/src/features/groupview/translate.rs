//! Long text a group wrote, with a translation on request.

use rune::{El, col};
use rune_kit::Kit;

use super::widgets::prose;
use crate::features::translate;
use crate::state::State;

/// `source` or its translation, with the button that swaps.
pub fn block(s: &State, k: &Kit, key: &str, source: &str) -> El {
    let shown = prose(k, translate::translation(s, key).unwrap_or(source));
    col()
        .w_full()
        .gap(2.0)
        .child(translate::translatable(s, k, &format!("translate-{key}"), key, source, shown))
        .children(translate::translation_status(s, k, key))
}
