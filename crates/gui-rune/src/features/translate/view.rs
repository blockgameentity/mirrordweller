//! What a view shows beside a text that can be translated.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::{failed_source, translate, translating, translation_note};
use crate::i18n;
use crate::state::State;
use crate::ui::{icon_button, icons};

/// `words`, which show the text of `key`, with the button that swaps them for their
/// translation and back at their right.
pub fn translatable(s: &State, k: &Kit, button: &str, key: &str, source: &str, words: El) -> El {
    let translated = super::translation(s, key).is_some();
    let label = if translated {
        i18n::t("ui.inbox.show_original", "Show original")
    } else {
        i18n::display("translation.translate")
    };
    let (key, source) = (key.to_owned(), source.to_owned());
    row().w_full().gap(4.0).items_start().child(words.grow(1.0).w(0.0)).child(icon_button(
        k,
        button,
        &icons::LANGUAGES,
        &label,
        translated,
        move |s, tx| translate(s, key.clone(), source.clone(), tx),
    ))
}

/// The line under a translatable text: a spinner while the answer for `key` is
/// on its way, why it failed with a button to try again, or from which language
/// into which the shown translation goes. `None` when there is nothing to say.
/// The translated text itself is `translation`, drawn by the view in its own
/// style.
pub fn translation_status(s: &State, k: &Kit, key: &str) -> Option<El> {
    let line = row().key(format!("translation-{key}")).gap(6.0).items_center();
    if translating(s, key) {
        let waiting = text(i18n::display("translation.translating")).font(k.ty.small);
        return Some(
            line.role("status")
                .label(i18n::display("translation.translate"))
                .child(Spinner::new().build(k))
                .child(waiting.color(k.c.text_muted)),
        );
    }
    let note = translation_note(s, key)?.to_owned();
    let Some(source) = failed_source(s, key).map(str::to_owned) else {
        return Some(line.child(text(note).font(crate::ui::small_print(k)).color(k.c.text_faint).wrap()));
    };
    let key = key.to_owned();
    let retry = Button::new(i18n::display("device_login.retry"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(&icons::ROTATE_CCW)
        .on_press_tx(move |s: &mut State, tx| translate(s, key.clone(), source.clone(), tx))
        .build(k)
        .key("translation-retry")
        .self_start();
    Some(
        col()
            .key("translation-failed")
            .w_full()
            .gap(4.0)
            .child(text(note).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap())
            .child(retry),
    )
}
