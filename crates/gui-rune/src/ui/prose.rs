//! What people wrote, and the links in it.

use rune::{El, Tx, row, text};
use rune_kit::Kit;

use crate::state::State;

/// Room around the words of a link, only seen while the pointer is on it.
const BLEED: f32 = 6.0;

/// A field for sentences, its name above it, that grows with what is written.
#[must_use]
pub fn text_area(
    k: &Kit,
    key: &str,
    label: &str,
    edit: &rune::TextEdit,
    rows: usize,
    on: impl Fn(&mut State) -> &mut rune::TextEdit + 'static,
) -> El {
    let area = rune_kit::TextArea::new(edit)
        .label(label.to_owned())
        .width(None)
        .auto_grow(rows, rows.max(8))
        .on_edit(on)
        .build(k)
        .key(key.to_owned())
        .w_full();
    let name = text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted).wrap();
    rune::col().w_full().gap(4.0).child(name).child(area)
}

/// A name that opens who or what it names, in line with the text around it.
#[must_use]
pub fn text_link(
    k: &Kit,
    key: &str,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .h(24.0)
        // It stands on the line of the words beside it.
        .my(-4.0)
        .gap(2.0)
        .px(BLEED)
        .mx(-BLEED)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_base).truncate().shrink().min_w(0.0))
        .child(rune::icon(&super::icons::CHEVRON_RIGHT, 12.0).color(k.c.icon_muted))
}

/// A name padded with spaces to stand out in VRChat's own lists, without them.
#[must_use]
pub fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Small print that may run over several lines: its own lines sit too close to read.
#[must_use]
pub fn small_print(k: &Kit) -> rune::TextStyle {
    k.ty.small.lh(15.0)
}

/// What somebody wrote about a world or themselves, on one line and with the characters
/// they typed: VRChat keeps "https://" as "https˸⁄⁄".
#[must_use]
pub fn plain_line(words: &str) -> String {
    one_line(&crate::searchpage::replace_bio_symbols(words))
}

/// Text laid out with spaces and empty lines for VRChat's font, without them, and with
/// the characters that were typed.
#[must_use]
pub fn tidy(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut gap = false;
    for line in words.lines().map(plain_line) {
        if line.is_empty() {
            gap = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push_str(if gap { "\n\n" } else { "\n" });
        }
        gap = false;
        out.push_str(&line);
    }
    out
}

/// A title has no full stop.
pub(super) fn heading_words(words: &str) -> String {
    let words = words.trim();
    match words.strip_suffix(['.', '。']) {
        // "Loading…" may be written with three dots.
        Some(bare) if !bare.ends_with('.') => bare.to_owned(),
        _ => words.to_owned(),
    }
}

/// News of one sentence reads as a title; a longer one keeps its full stops.
pub(super) fn news_words(words: &str) -> String {
    let title = heading_words(words);
    if title.contains(['\n', '。']) || [". ", "! ", "? "].iter().any(|end| title.contains(end)) {
        return words.trim().to_owned();
    }
    title
}

/// What explains it is a sentence, and ends like one.
pub(super) fn sentence(words: &str) -> String {
    let words = words.trim();
    match words.chars().next_back() {
        Some(last) if matches!(last, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}') => format!("{words}。"),
        Some(last) if last.is_alphabetic() => format!("{words}."),
        _ => words.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_have_no_full_stop_and_what_explains_them_has_one() {
        assert_eq!(heading_words("No groups yet."), "No groups yet");
        assert_eq!(heading_words("Loading..."), "Loading...");
        assert_eq!(heading_words("まだありません。"), "まだありません");
        assert_eq!(news_words("Failed to read image."), "Failed to read image");
        assert_eq!(news_words("It didn't open. Try again."), "It didn't open. Try again.");
        assert_eq!(news_words("保存できません。もう一度お試しください。"), "保存できません。もう一度お試しください。");
        assert_eq!(sentence("Try a broader search"), "Try a broader search.");
        assert_eq!(sentence("別の言葉を試してください"), "別の言葉を試してください。");
        assert_eq!(sentence("Is VRChat running?"), "Is VRChat running?");
        assert_eq!(sentence("HTTP 429"), "HTTP 429");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn padding_goes_and_paragraphs_stay() {
        assert_eq!(one_line("  Beta 2.2   [Idle]\u{3000} [rng] "), "Beta 2.2 [Idle] [rng]");
        assert_eq!(tidy("\n   [18+ ONLY]     [Trusted]\n\n\n\n  Rules:\n1. Be kind  \n"), "[18+ ONLY] [Trusted]\n\nRules:\n1. Be kind");
        assert_eq!(tidy(" \n "), "");
        assert_eq!(tidy("Join us˸\nhttps˸⁄⁄vrc.group⁄DRINK.1497  ≺3"), "Join us:\nhttps://vrc.group/DRINK.1497 <3");
        assert_eq!(plain_line(" Come in ǃ\n\nhttps˸⁄⁄vrc.group "), "Come in ! https://vrc.group");
    }
}
