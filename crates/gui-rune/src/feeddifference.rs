//! `FeedDifferenceHtml`, ported 1:1 from
//! `src/features/feed/components/FeedDifferenceHtml.ts`.
//!
//! The bio and description diffs are word-level: the longest common run of
//! words stays plain, the run that only the old text had is wrapped in the
//! deletion marker and the run only the new text had in the addition marker.
//! The markers carry `{{text}}` where the run's words go.

/// The default addition marker, `markerAddition`.
pub const ADDITION_MARKER: &str =
    "<span class=\"rounded bg-primary/10 px-0.5 text-primary\">{{text}}</span>";
/// The default deletion marker, `markerDeletion`.
pub const DELETION_MARKER: &str =
    "<span class=\"rounded bg-destructive/10 px-0.5 text-destructive line-through\">{{text}}</span>";

/// `escapeHtml`: the five HTML-sensitive characters, then newlines as `<br>`.
#[must_use]
pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            '\n' => out.push_str("<br>"),
            other => out.push(other),
        }
    }
    out
}

/// `escapeHtml` split into words: on whitespace, and again around each `<br>`,
/// which keeps a line break its own token.
fn words(value: &str) -> Vec<String> {
    let escaped = escape_html(value);
    let mut out = Vec::new();
    for word in escaped.split_whitespace() {
        // `split(/(<br>)/)` keeps the separator.
        let mut rest = word;
        while let Some(index) = rest.find("<br>") {
            let (head, tail) = rest.split_at(index);
            if !head.is_empty() {
                out.push(head.to_owned());
            }
            out.push("<br>".to_owned());
            rest = &tail["<br>".len()..];
        }
        if !rest.is_empty() {
            out.push(rest.to_owned());
        }
    }
    out
}

/// The longest run of matching words between the two ranges.
fn longest_match(
    old_words: &[String],
    new_words: &[String],
    old_start: usize,
    old_end: usize,
    new_start: usize,
    new_end: usize,
) -> (usize, usize, usize) {
    let mut best = (old_start, new_start, 0);
    for j in new_start..new_end {
        for i in old_start..old_end {
            let mut size = 0;
            while i + size < old_end
                && j + size < new_end
                && old_words[i + size] == new_words[j + size]
            {
                size += 1;
            }
            if size > best.2 {
                best = (i, j, size);
            }
        }
    }
    best
}

/// `build`: the range's words joined, split again on `<br>`, each part wrapped
/// in `pattern` with the breaks left outside it.
fn build(word_list: &[String], start: usize, end: usize, pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    let joined = word_list[start..end]
        .iter()
        .filter(|word| !word.is_empty())
        .cloned()
        .collect::<Vec<String>>()
        .join(" ");
    for (index, part) in joined.split("<br>").enumerate() {
        if index > 0 {
            out.push("<br>".to_owned());
        }
        if !part.is_empty() {
            // A replacement, not a substitution pattern, so `$&` in the text
            // stays literal, as the arrow function in the original guarantees.
            out.push(pattern.replace("{{text}}", part));
        }
    }
    out
}

/// `buildDiff`: the common runs plain, everything else marked.
fn build_diff(
    old_words: &[String],
    new_words: &[String],
    old_start: usize,
    old_end: usize,
    new_start: usize,
    new_end: usize,
    addition: &str,
    deletion: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let (match_old, match_new, size) =
        longest_match(old_words, new_words, old_start, old_end, new_start, new_end);
    if size > 0 {
        if old_start < match_old || new_start < match_new {
            out.extend(build_diff(
                old_words, new_words, old_start, match_old, new_start, match_new, addition, deletion,
            ));
        }
        out.push(
            old_words[match_old..match_old + size]
                .join(" "),
        );
        if match_old + size < old_end || match_new + size < new_end {
            out.extend(build_diff(
                old_words,
                new_words,
                match_old + size,
                old_end,
                match_new + size,
                new_end,
                addition,
                deletion,
            ));
        }
    } else {
        if old_start < old_end {
            out.extend(build(old_words, old_start, old_end, deletion));
        }
        if new_start < new_end {
            out.extend(build(new_words, new_start, new_end, addition));
        }
    }
    out
}

/// `formatDifferenceHtml` with the component's default markers.
#[must_use]
pub fn format_difference_html(old_value: &str, new_value: &str) -> String {
    format_difference_marked(old_value, new_value, ADDITION_MARKER, DELETION_MARKER)
}

/// `formatDifferenceHtml`: the two values diffed word by word.
#[must_use]
pub fn format_difference_marked(
    old_value: &str,
    new_value: &str,
    addition: &str,
    deletion: &str,
) -> String {
    let old_words = words(old_value);
    let new_words = words(new_value);
    let joined = build_diff(
        &old_words,
        &new_words,
        0,
        old_words.len(),
        0,
        new_words.len(),
        addition,
        deletion,
    )
    .join(" ");
    collapse_breaks(&joined)
}

/// `replace(/<br>[ ]+<br>/g, '<br><br>')` then `replace(/<br> /g, '<br>')`: the
/// spaces a word join leaves between two breaks are squeezed out.
fn collapse_breaks(joined: &str) -> String {
    let mut out = String::with_capacity(joined.len());
    let bytes = joined.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if joined[index..].starts_with("<br>") {
            out.push_str("<br>");
            index += 4;
            // Any run of spaces straight after a break is dropped, and a break
            // that follows the run keeps no space between them.
            let start = index;
            while index < bytes.len() && bytes[index] == b' ' {
                index += 1;
            }
            if joined[index..].starts_with("<br>") {
                index += 4;
                out.push_str("<br>");
                // The second break can be followed by spaces of its own.
                while index < bytes.len() && bytes[index] == b' ' {
                    index += 1;
                }
            } else {
                let _ = start;
            }
            continue;
        }
        let character = joined[index..].chars().next().unwrap_or(' ');
        out.push(character);
        index += character.len_utf8();
    }
    out
}

#[cfg(test)]
#[path = "feeddifference_tests.rs"]
mod tests;
