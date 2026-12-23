//! A friend's languages: short codes, with the names on hover.

use rune::{El, row, text};
use rune_kit::Kit;

use crate::i18n;

/// `languageDetail`: the name, the native name when it differs, and the code.
fn detail(key: &str, native: &str) -> String {
    let name = i18n::t(&format!("common.spoken_language.{key}"), native);
    let code = key.to_uppercase();
    if native.is_empty() || native == name {
        format!("{name} ({code})")
    } else {
        format!("{name} · {native} ({code})")
    }
}

pub fn badges(k: &Kit, languages: &[(String, String)]) -> El {
    row().gap(4.0).items_center().children(languages.iter().map(|(key, native)| {
        row()
            .key(format!("language-{key}"))
            .px(5.0)
            .h(20.0)
            .items_center()
            .radius(4.0)
            .border(1.0, k.c.border_muted)
            .label(detail(key, native))
            .help(detail(key, native))
            .child(text(key.to_uppercase()).font(k.ty.small).color(k.c.text_muted))
    }))
}
