//! Tests moved out of `shortcuts.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn ev(key: Key, cmd: bool, shift: bool, alt: bool) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods { cmd, shift, alt, ctrl: false, logo: false },
    }
}

fn text(s: &str) -> Key {
    Key::Text(s.to_owned())
}

#[test]
fn every_shortcut_has_a_matching_last_token() {
    for definition in GLOBAL.iter().chain(PAGE.iter()) {
        let last = definition.keys.last().expect("chord is not empty");
        // `shortcut-hints` is deliberately a bare modifier: its whole job is
        // to fire while `Mod` is held with nothing else pressed.
        if definition.id == "shortcut-hints" {
            assert_eq!(definition.keys, &[Token::Mod]);
            continue;
        }
        assert!(
            !matches!(last, Token::Mod | Token::Shift | Token::Alt),
            "{} ends on a modifier",
            definition.id
        );
    }
}

#[test]
fn quick_search_matches_ctrl_k() {
    let found = find(&ev(text("k"), true, false, false)).expect("ctrl+k");
    assert_eq!(found.id, "quick-search");
    // Shift and Alt are ignored modifiers for it.
    assert_eq!(find(&ev(text("k"), true, true, false)).map(|d| d.id), Some("quick-search"));
    // Without the primary modifier nothing matches.
    assert!(find(&ev(text("k"), false, false, false)).is_none());
}

#[test]
fn a_chord_needs_every_modifier() {
    assert_eq!(find(&ev(text(","), true, false, false)).map(|d| d.id), Some("settings"));
    // `settings` lists Shift as an ignored modifier, so Shift+, still matches.
    assert_eq!(find(&ev(text(","), true, true, false)).map(|d| d.id), Some("settings"));
    // `zoom-out` ignores no modifier, so Alt+- is not it.
    assert_eq!(find(&ev(text("-"), true, false, false)).map(|d| d.id), Some("zoom-out"));
    assert!(find(&ev(text("-"), true, false, true)).is_none());
}

#[test]
fn shift_and_alt_chords_are_ordered() {
    let ids = |e: KeyEvent| find(&e).map(|d| d.id);
    assert_eq!(ids(ev(text("b"), true, false, false)), Some("collapse-nav"));
    assert_eq!(ids(ev(text("b"), true, true, false)), Some("friends-sidebar"));
    assert_eq!(ids(ev(text("t"), true, true, true)), Some("theme-safe-mode"));
    // `collapse-nav` ignores Alt, so Alt+B is still collapse-nav.
    assert_eq!(ids(ev(text("b"), true, false, true)), Some("collapse-nav"));
    // `friends-sidebar` only ignores Alt, so extra Shift-Alt still reaches it.
    assert_eq!(ids(ev(text("b"), true, true, true)), Some("friends-sidebar"));
}

#[test]
fn digits_are_the_navigation_positions() {
    let definition = find(&ev(text("3"), true, false, false)).expect("ctrl+3");
    assert_eq!(definition.id, "nav-position");
    assert!(!definition.allow_repeat);
    assert!(definition.always_prevent_default);
    // 0 is not in the 1–9 range: Ctrl+0 is zoom-reset instead.
    assert_eq!(find(&ev(text("0"), true, false, false)).map(|d| d.id), Some("zoom-reset"));
    assert!(find(&ev(text("a"), true, false, false)).is_none());
}

#[test]
fn named_keys_match_their_variants() {
    assert!(find(&ev(Key::Escape, true, false, false)).is_none());
    let page_escape = PAGE
        .iter()
        .filter(|d| matches(d, &ev(Key::Escape, false, false, false)))
        .count();
    assert_eq!(page_escape, 2, "image-close and clear-selection");
    assert!(find(&ev(Key::Delete, true, false, false)).is_none());
    assert!(PAGE
        .iter()
        .any(|d| d.id == "screenshot-delete" && matches(d, &ev(Key::Delete, false, false, false))));
    assert!(PAGE
        .iter()
        .any(|d| d.id == "screenshot-fullscreen" && matches(d, &ev(text(" "), false, false, false))));
}

#[test]
fn help_groups_cover_every_labelled_shortcut() {
    let groups = help_groups();
    let listed: usize = groups.iter().map(|(_, items)| items.len()).sum();
    let labelled = GLOBAL.iter().chain(PAGE.iter()).filter(|d| d.label_key.is_some()).count();
    assert_eq!(listed, labelled);
    // The general group comes first, as in SHORTCUT_GROUP_ORDER.
    assert_eq!(groups[0].0, ShortcutGroup::General);
    // Every item resolves to a real label key.
    for (_, items) in &groups {
        for (label, keys) in items {
            assert!(label.contains('.'), "label {label}");
            assert!(!keys.is_empty());
        }
    }
}

#[test]
fn chord_labels_use_the_host_modifier() {
    let collapse = GLOBAL.iter().find(|d| d.id == "collapse-nav").expect("defined");
    assert_eq!(chord_label(collapse.keys, false), "Ctrl+B");
    assert_eq!(chord_label(collapse.keys, true), "Cmd+B");
    let nav = GLOBAL.iter().find(|d| d.id == "nav-position").expect("defined");
    assert_eq!(chord_label(nav.keys, false), "Ctrl+1–9");
}

#[test]
fn registry_ids_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for definition in GLOBAL.iter().chain(PAGE.iter()) {
        assert!(seen.insert(definition.id), "duplicate id {}", definition.id);
    }
}
