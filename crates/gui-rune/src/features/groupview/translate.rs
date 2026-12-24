//! Long text a group wrote, with a translation on request.

use rune::{El, col};
use rune_kit::Kit;

use super::widgets::prose;
use crate::features::translate;
use crate::i18n;
use crate::state::State;

/// `source` or its translation, with the button that swaps.
pub fn block(s: &State, k: &Kit, key: &str, source: &str) -> El {
    let translated = translate::translation(s, key);
    let label = if translated.is_some() {
        i18n::t("ui.groupview.show_original", "Show original")
    } else {
        i18n::display("translation.translate")
    };
    let (name, text) = (key.to_owned(), source.to_owned());
    let swap = crate::ui::text_button(k, &format!("translate-{key}"), &label, move |s, tx| {
        translate::translate(s, name.clone(), text.clone(), tx);
    });
    col()
        .w_full()
        .gap(2.0)
        .child(prose(k, translated.unwrap_or(source), vec![swap]))
        .children(translate::translation_status(s, k, key))
}
