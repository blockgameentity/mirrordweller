//! Long text a group wrote, cut to a few lines, with a translation on request.

use rune::{El, col};
use rune_kit::{ButtonVariant, Kit};

use super::widgets::{button, expandable};
use crate::features::assistant;
use crate::i18n;
use crate::state::State;

/// `source` or its translation, cut to `lines`, with the button that swaps.
pub fn block(s: &State, k: &Kit, key: &str, source: &str, lines: usize) -> El {
    let translated = assistant::translation(s, key);
    let label = if translated.is_some() {
        i18n::t("ui.groupview.show_original", "Show original")
    } else {
        i18n::display("translation.translate")
    };
    let (name, text) = (key.to_owned(), source.to_owned());
    col()
        .w_full()
        .gap(2.0)
        .items_start()
        .child(expandable(s, k, key, translated.unwrap_or(source), lines))
        .children(assistant::translation_status(s, k, key))
        .child(button(k, &format!("translate-{key}"), &label, ButtonVariant::Ghost, move |s, tx| {
            assistant::translate(s, name.clone(), text.clone(), tx);
        }))
}
