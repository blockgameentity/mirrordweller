//! What is said about an instance beside its world's name: the region it runs in,
//! whether it is closed or strict, and whether it is age-gated.

use rune::{El, col};
use rune_kit::Kit;

use crate::location::{is_real_instance, parse_location, resolve_region};
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

/// Whether the preference hides what this age-gated instance is.
pub fn restricted(s: &State, location: &str) -> bool {
    !s.features.feed.prefs.show_age_gated && parse_location(location).age_gate
}

/// The region code an instance is marked with, if it is one it knows.
pub fn region(location: &str) -> Option<String> {
    if !is_real_instance(location) {
        return None;
    }
    let parsed = parse_location(location);
    if parsed.instance_id.is_empty() {
        return None;
    }
    let code = resolve_region(&parsed).to_lowercase();
    ["us", "use", "usw", "eu", "jp"].contains(&code.as_str()).then_some(code)
}

fn mark(k: &Kit, icon: &'static rune::Icon, key: String, help: String) -> El {
    col()
        .key(key)
        .size(14.0, 14.0)
        .center()
        .help(help.clone())
        .label(help)
        .child(rune::icon(icon, 12.0).color(k.c.icon_muted))
}

/// The region's flag, which goes before the name. `key` is unique on screen.
pub fn before(s: &State, k: &Kit, location: &str, key: &str) -> Option<El> {
    if restricted(s, location) {
        let help = i18n::display("dialog.user.info.instance_age_restricted_tooltip");
        return Some(mark(k, &icons::LOCK, format!("feed-restricted-{key}"), help));
    }
    crate::ui::region_flag(k, &region(location)?).map(|badge| badge.key(format!("feed-region-{key}")))
}

/// The marks that follow the place: age gate, closed, strict.
pub fn after(s: &State, k: &Kit, location: &str, key: &str) -> Vec<El> {
    let parsed = parse_location(location);
    let mut out = Vec::new();
    if parsed.instance_id.is_empty() || restricted(s, location) {
        return out;
    }
    if parsed.age_gate {
        out.push(crate::ui::age_mark(k, format!("feed-age-{key}")));
    }
    if s.store.closed.contains(location) {
        let help = i18n::display("dialog.user.info.instance_closed");
        out.push(mark(k, &icons::TRIANGLE_ALERT, format!("feed-closed-{key}"), help));
    }
    if parsed.strict {
        let help = i18n::display("dialog.world.label.strict");
        out.push(mark(k, &icons::LOCK, format!("feed-strict-{key}"), help));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_region_of_a_real_instance_is_tagged() {
        assert_eq!(region("wrld_1:2~region(eu)").as_deref(), Some("eu"));
        assert_eq!(region("wrld_1:2").as_deref(), Some("us"));
        assert_eq!(region("private"), None);
        assert_eq!(region("wrld_1"), None);
    }
}
