//! A word-by-word difference between two texts.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Same,
    Added,
    Removed,
}

/// Words and line breaks, so a break survives the comparison.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push("\n");
        }
        out.extend(line.split_whitespace());
    }
    out
}

/// The longest run shared by both, as (old start, new start, length).
fn longest(old: &[&str], new: &[&str]) -> (usize, usize, usize) {
    let mut best = (0, 0, 0);
    let mut previous = vec![0usize; new.len() + 1];
    for (i, word) in old.iter().enumerate() {
        let mut current = vec![0usize; new.len() + 1];
        for j in 0..new.len() {
            if *word == new[j] {
                current[j + 1] = previous[j] + 1;
                if current[j + 1] > best.2 {
                    best = (i + 1 - current[j + 1], j + 1 - current[j + 1], current[j + 1]);
                }
            }
        }
        previous = current;
    }
    best
}

fn walk<'a>(old: &[&'a str], new: &[&'a str], out: &mut Vec<(Mark, &'a str)>) {
    let (i, j, size) = longest(old, new);
    if size == 0 {
        out.extend(old.iter().map(|word| (Mark::Removed, *word)));
        out.extend(new.iter().map(|word| (Mark::Added, *word)));
        return;
    }
    walk(&old[..i], &new[..j], out);
    out.extend(old[i..i + size].iter().map(|word| (Mark::Same, *word)));
    walk(&old[i + size..], &new[j + size..], out);
}

/// The text to show and the byte range of each changed word in it.
pub fn difference(old: &str, new: &str) -> (String, Vec<(Mark, std::ops::Range<usize>)>) {
    let mut marked = Vec::new();
    walk(&words(old), &words(new), &mut marked);
    let mut text = String::new();
    let mut ranges: Vec<(Mark, std::ops::Range<usize>)> = Vec::new();
    for (mark, word) in marked {
        if word == "\n" {
            text.push('\n');
            continue;
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push(' ');
        }
        let start = text.len();
        text.push_str(word);
        if mark != Mark::Same {
            match ranges.last_mut() {
                // Neighbouring words of one change share a highlight.
                Some((last, range)) if *last == mark && range.end + 1 == start => {
                    range.end = text.len();
                }
                _ => ranges.push((mark, start..text.len())),
            }
        }
    }
    (text, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_words_are_marked_and_the_rest_kept() {
        let (text, ranges) = difference("I like cats\nbye", "I like big dogs\nbye");
        assert_eq!(text, "I like cats big dogs\nbye");
        let marked: Vec<(Mark, &str)> =
            ranges.iter().map(|(mark, range)| (*mark, &text[range.clone()])).collect();
        assert_eq!(marked, [(Mark::Removed, "cats"), (Mark::Added, "big dogs")]);
    }
}
