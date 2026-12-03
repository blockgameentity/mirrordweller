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
    assert_eq!(plural("no.such.count", 2), "No Such Count Other");
}

#[test]
fn every_block_is_sorted_and_has_no_duplicate_key() {
    let all = entries();
    assert!(all.len() > 6000, "{}", all.len());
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
