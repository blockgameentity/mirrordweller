//! The region an instance is hosted in, as a small tag.

use rune::{El, el, text};
use rune_kit::Kit;

use crate::i18n;

/// Nothing when the region is not known. Give the tag its own key where one
/// region can show twice side by side.
pub fn region_badge(k: &Kit, code: String) -> Option<El> {
    if code.is_empty() {
        return None;
    }
    let words = i18n::display_with("component.region_code_badge.dynamic.region_value", &[("value", &code)]);
    Some(
        el().key(format!("region-{code}"))
            .h(16.0)
            .px(4.0)
            .center()
            .radius(4.0)
            .fill(k.c.surface_raised)
            .border(1.0, k.c.border_base)
            .help(words.clone())
            .label(words)
            .child(text(code).font(k.ty.small_medium).color(k.c.text_muted)),
    )
}
