//! Checks that the compiled table matches the ways the shell uses it.

use super::*;

#[test]
fn a_known_key_gives_the_english_string() {
    assert_eq!(translate("app_menu.help"), Some("Help"));
    assert_eq!(label("app_menu.help"), "Help");
    assert_eq!(display("nav_tooltip.feed"), "Feed");
}

#[test]
fn an_unknown_or_empty_key_falls_back_to_the_key_or_its_last_words() {
    assert_eq!(translate("no.such.key"), None);
    assert_eq!(label("no.such.key"), "no.such.key");
    assert_eq!(display("no.such.key"), "Key");
    assert_eq!(display("view.tools.some_new_row"), "Some New Row");
    assert_eq!(display(""), "");
    assert_eq!(display("noseparators"), "Noseparators");
    assert_eq!(display("trailing_underscore_"), "Trailing Underscore");
}

#[test]
fn a_plural_sentence_picks_its_form_and_fills_the_count() {
    assert_eq!(plural("view.favorite.selection.count", 1), "1 item selected");
    assert_eq!(plural("view.favorite.selection.count", 2), "2 items selected");
    assert_eq!(plural("view.favorite.selection.count", 0), "0 items selected");
    // An unknown base falls back to the humanised key rather than panicking.
    assert_eq!(plural("no.such.count", 2), "Count Other");
}

#[test]
fn every_block_is_sorted_and_has_no_duplicate_key() {
    let all = entries();
    assert!(all.len() > 5900, "{}", all.len());
    let mut sorted = all.clone();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    sorted.dedup_by(|a, b| a.0 == b.0);
    assert_eq!(sorted.len(), all.len(), "a key appears twice");
    for block in BLOCKS {
        assert!(
            block.windows(2).all(|pair| pair[0].0 < pair[1].0),
            "a block is out of order"
        );
    }
}

#[test]
fn a_block_boundary_key_is_still_found() {
    // The first key of every block after the first one, which a search that
    // only looked at one block would miss.
    for block in BLOCKS.iter().skip(1) {
        let key = block[0].0;
        assert_eq!(translate(key), Some(block[0].1), "{key}");
    }
}

/// A key written anywhere, such as one side of an `if`, is a text or the start
/// of the keys built from it.
#[test]
fn every_literal_key_is_in_the_dictionary() {
    const SPACES: [&str; 9] = [
        "view.", "dialog.", "common.", "prompt.", "message.", "component.", "table.",
        "side_panel.", "empty_state.",
    ];
    let all = entries();
    let known = |key: &str| {
        all.iter().any(|(entry, _)| {
            entry.strip_prefix(key).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '_']))
        })
    };
    let mut missing = Vec::new();
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = dirs.pop() {
        for path in std::fs::read_dir(dir).expect("source directory").flatten().map(|e| e.path()) {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if path.is_dir() {
                if name != "i18n" {
                    dirs.push(path);
                }
                continue;
            }
            if !name.ends_with(".rs") || name.contains("test") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("source file");
            for quoted in source.split('"') {
                let key = SPACES.iter().any(|space| quoted.len() > space.len() && quoted.starts_with(space))
                    && quoted.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
                    && !quoted.ends_with('.');
                // `t` carries its English with it, so its key may be new.
                if key && !known(quoted) && !source.contains(&format!("t(\"{quoted}\"")) {
                    missing.push(format!("{}: {quoted}", path.display()));
                }
            }
        }
    }
    assert!(missing.is_empty(), "no such text:\n{}", missing.join("\n"));
}

/// Every `display("…")` in the interface names a text that exists. A misspelt
/// key would show as odd English in every language.
#[test]
fn every_text_the_interface_asks_for_exists() {
    fn scan(dir: &std::path::Path, missing: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("source directory").flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan(&path, missing);
            } else if path.extension().is_some_and(|end| end == "rs") {
                let source = std::fs::read_to_string(&path).expect("source file");
                for call in source.split("plural(\"").skip(1) {
                    let base = call.split('"').next().unwrap_or_default();
                    if base.contains('.') && !base.starts_with("ui.") && lookup(&format!("{base}_other")).is_none() {
                        missing.push(format!("{}: {base}_other", path.display()));
                    }
                }
                // A sentence with a count has no text under its bare name.
                for quoted in source.split('"') {
                    let counted = quoted.contains('.')
                        && lookup(quoted).is_none()
                        && lookup(&format!("{quoted}_other")).is_some();
                    let direct = source.contains(&format!("display_with(\"{quoted}\""));
                    if counted && (direct || !(source.contains("plural(") || source.contains("counted("))) {
                        missing.push(format!("{}: {quoted} needs plural()", path.display()));
                    }
                }
                for call in source.split("display_with(\"").skip(1) {
                    let key = call.split('"').next().unwrap_or_default();
                    if key.contains('.') && !key.contains('{') && lookup(key).is_none() {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
                for call in source.split("display(\"").skip(1) {
                    let key = call.split('"').next().unwrap_or_default();
                    if key.contains('.') && !key.contains('{') && lookup(key).is_none() {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
            }
        }
    }
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut missing = Vec::new();
    for part in ["features", "shell", "ui"] {
        scan(&source.join(part), &mut missing);
    }
    assert!(missing.is_empty(), "no such text:\n{}", missing.join("\n"));
}

#[test]
fn a_colon_stands_as_the_language_sets_it() {
    assert_eq!(labelled("Size", 3), "Size: 3");
    assert_eq!((colon("fr"), colon("ja")), ("\u{a0}: ", "\u{ff1a}"));
}
