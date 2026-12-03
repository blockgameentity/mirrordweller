//! Chatbox config editing, ported 1:1 from
//! `src/features/tools/chatbox/chatboxConfig.ts`.

/// The variables a chatbox template may reference, in declaration order.
pub static VARIABLES: &[&str] = &[
    "time", "track", "title", "artist", "album", "progress", "position", "duration", "cpu",
    "memory", "gpu", "vram", "gputemp", "session", "heartrate",
];

/// `CHATBOX_VARIABLE_LABEL_KEYS`.
#[must_use]
pub fn variable_label_key(variable: &str) -> Option<String> {
    VARIABLES
        .contains(&variable)
        .then(|| format!("view.tools.chatbox.variables.{variable}"))
}

/// `templateVariables`: the known variables a template mentions, in template
/// order and without duplicates.
#[must_use]
pub fn template_variables(template: &str) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = Vec::new();
    for captured in RegexBraces::new(template) {
        if let Some(known) = VARIABLES.iter().find(|variable| **variable == captured) {
            if !found.contains(known) {
                found.push(known);
            }
        }
    }
    found
}

/// `/\{([a-zA-Z]+)\}/g`: yields the identifier inside each `{...}`.
struct RegexBraces<'a> {
    template: &'a str,
    index: usize,
}

impl<'a> RegexBraces<'a> {
    fn new(template: &'a str) -> Self {
        Self { template, index: 0 }
    }
}

impl<'a> Iterator for RegexBraces<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.template.as_bytes();
        while self.index < bytes.len() {
            if bytes[self.index] != b'{' {
                self.index += 1;
                continue;
            }
            let start = self.index + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
                end += 1;
            }
            // The closing brace must follow at least one letter.
            if end > start && end < bytes.len() && bytes[end] == b'}' {
                self.index = end + 1;
                return Some(&self.template[start..end]);
            }
            self.index += 1;
        }
        None
    }
}

/// `insertAtCursor`: replaces the selection with `insertion`.
#[must_use]
pub fn insert_at_cursor(text: &str, insertion: &str, start: usize, end: usize) -> (String, usize) {
    // The offsets are character offsets, so a multi-byte character is never cut
    // in half, and an out-of-range or inverted selection is clamped.
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let start = start.min(len);
    let end = end.min(len).max(start);
    let mut out: String = chars[..start].iter().collect();
    out.push_str(insertion);
    out.extend(&chars[end..]);
    (out, start + insertion.chars().count())
}

/// `chatboxCharCount`: characters, not bytes.
#[must_use]
pub fn char_count(text: &str) -> usize {
    text.chars().count()
}

/// A page line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub template: String,
    pub formats: Vec<(String, String)>,
}

/// A page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: String,
    pub enabled: bool,
    pub seconds: u32,
    pub lines: Vec<Line>,
}

/// A page as `createChatboxPage` makes it.
#[must_use]
pub fn new_page(id: impl Into<String>) -> Page {
    Page {
        id: id.into(),
        enabled: true,
        seconds: 8,
        lines: Vec::new(),
    }
}

/// `moveById`: the reordered list, or `None` when the move is a no-op.
#[must_use]
pub fn move_by_id<T: Clone>(items: &[T], id_of: impl Fn(&T) -> &str, active_id: &str, over_id: &str) -> Option<Vec<T>> {
    let from = items.iter().position(|item| id_of(item) == active_id)?;
    let to = items.iter().position(|item| id_of(item) == over_id)?;
    if from == to {
        return None;
    }
    let mut next = items.to_vec();
    let moved = next.remove(from);
    next.insert(to, moved);
    Some(next)
}

/// `moveChatboxPage`.
#[must_use]
pub fn move_page(pages: &[Page], active_id: &str, over_id: &str) -> Option<Vec<Page>> {
    move_by_id(pages, |page| page.id.as_str(), active_id, over_id)
}

/// `moveChatboxLine`.
#[must_use]
pub fn move_line(lines: &[Line], active_id: &str, over_id: &str) -> Option<Vec<Line>> {
    move_by_id(lines, |line| line.id.as_str(), active_id, over_id)
}

/// The status fields `secondsUntilNextPage` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub activity_is_status: bool,
    pub page_count: u32,
    /// `None` when the value is absent, which is not the same as zero.
    pub pause_reason_present: bool,
    pub page_duration_seconds: Option<i64>,
    pub page_elapsed_seconds: Option<i64>,
}

/// `secondsUntilNextPage`: seconds left on the current page, or `None` when the
/// status cannot answer.
#[must_use]
pub fn seconds_until_next_page(status: &Status, received_at: i64, now: i64) -> Option<i64> {
    if !status.activity_is_status
        || status.page_count < 2
        || status.pause_reason_present
    {
        return None;
    }
    let duration = status.page_duration_seconds?;
    let elapsed_base = status.page_elapsed_seconds?;
    let elapsed = elapsed_base.saturating_add((now - received_at).div_euclid(1000));
    Some((duration - elapsed).max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str) -> Line {
        Line {
            id: id.to_owned(),
            template: String::new(),
            formats: Vec::new(),
        }
    }

    #[test]
    fn variables_have_label_keys_and_the_known_set() {
        assert_eq!(VARIABLES.len(), 15);
        for variable in VARIABLES {
            let key = variable_label_key(variable).expect("known");
            assert_eq!(key, format!("view.tools.chatbox.variables.{variable}"));
        }
        assert!(variable_label_key("nope").is_none());
        assert!(variable_label_key("").is_none());
    }

    #[test]
    fn templates_report_their_known_variables() {
        assert_eq!(
            template_variables("{title} by {artist}"),
            vec!["title", "artist"]
        );
        // Unknown variables and duplicates are ignored.
        assert_eq!(template_variables("{title} {nope} {title}"), vec!["title"]);
        // Braces that aren't a plain identifier do not match.
        assert_eq!(template_variables("{ti tle}"), Vec::<&str>::new());
        assert_eq!(template_variables("{}"), Vec::<&str>::new());
        assert_eq!(template_variables("{title"), Vec::<&str>::new());
        assert_eq!(template_variables("title}"), Vec::<&str>::new());
        assert_eq!(template_variables("{t1}"), Vec::<&str>::new());
        assert_eq!(template_variables(""), Vec::<&str>::new());
        // Order follows the template, not the variable list.
        assert_eq!(
            template_variables("{duration} then {time}"),
            vec!["duration", "time"]
        );
    }

    #[test]
    fn insertion_replaces_the_selection() {
        let (text, cursor) = insert_at_cursor("hello world", "{title}", 6, 11);
        assert_eq!(text, "hello {title}");
        assert_eq!(cursor, 13);
        // An empty selection is a plain insert at the cursor.
        let (text, cursor) = insert_at_cursor("ab", "X", 1, 1);
        assert_eq!(text, "aXb");
        assert_eq!(cursor, 2);
        // Boundaries clamp instead of panicking.
        let (text, _) = insert_at_cursor("abc", "Z", 99, 99);
        assert_eq!(text, "abcZ");
        let (text, _) = insert_at_cursor("", "Z", 0, 0);
        assert_eq!(text, "Z");
        // An inverted selection is treated as empty at the start.
        let (text, _) = insert_at_cursor("abcd", "Z", 2, 1);
        assert_eq!(text, "abZcd");
        // Multi-byte text is not split mid-character.
        let (text, _) = insert_at_cursor("héllo", "é", 1, 2);
        assert_eq!(text, "héllo");
    }

    #[test]
    fn the_character_count_is_not_the_byte_count() {
        assert_eq!(char_count("abc"), 3);
        assert_eq!(char_count("日本語"), 3);
        assert_eq!(char_count(""), 0);
        assert_eq!(char_count("a👍b"), 3);
    }

    #[test]
    fn a_new_page_matches_the_web_defaults() {
        let page = new_page("p1");
        assert_eq!(page.id, "p1");
        assert!(page.enabled);
        assert_eq!(page.seconds, 8);
        assert!(page.lines.is_empty());
    }

    #[test]
    fn pages_move_and_invalid_moves_do_nothing() {
        let pages = vec![new_page("a"), new_page("b"), new_page("c")];
        let moved = move_page(&pages, "a", "c").expect("moved");
        let ids: Vec<&str> = moved.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["b", "c", "a"]);
        assert!(move_page(&pages, "a", "a").is_none());
        assert!(move_page(&pages, "a", "zz").is_none());
        assert!(move_page(&pages, "zz", "a").is_none());
        assert!(move_page(&[], "a", "b").is_none());
    }

    #[test]
    fn lines_move_like_pages() {
        let lines = vec![line("l1"), line("l2"), line("l3")];
        let moved = move_line(&lines, "l3", "l1").expect("moved");
        let ids: Vec<&str> = moved.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids, vec!["l3", "l1", "l2"]);
        assert!(move_line(&lines, "l1", "l1").is_none());
    }

    #[test]
    fn the_countdown_needs_a_multi_page_status() {
        let base = Status {
            activity_is_status: true,
            page_count: 3,
            pause_reason_present: false,
            page_duration_seconds: Some(8),
            page_elapsed_seconds: Some(2),
        };
        assert_eq!(seconds_until_next_page(&base, 0, 0), Some(6));
        assert_eq!(seconds_until_next_page(&base, 0, 1_000), Some(5));
        assert_eq!(seconds_until_next_page(&base, 0, 9_000), Some(0));
        // `Math.floor((now - receivedAt) / 1000)` of a negative delta subtracts a
        // negative, so the countdown grows — the same as the web build.
        assert_eq!(seconds_until_next_page(&base, 5_000, 0), Some(11));
    }

    #[test]
    fn a_countdown_that_cannot_be_computed_is_none() {
        let base = Status {
            activity_is_status: true,
            page_count: 3,
            pause_reason_present: false,
            page_duration_seconds: Some(8),
            page_elapsed_seconds: Some(2),
        };
        let with = |f: &dyn Fn(&mut Status)| {
            let mut status = base.clone();
            f(&mut status);
            status
        };
        assert_eq!(
            seconds_until_next_page(&with(&|s| s.activity_is_status = false), 0, 0),
            None
        );
        assert_eq!(seconds_until_next_page(&with(&|s| s.page_count = 1), 0, 0), None);
        assert_eq!(
            seconds_until_next_page(&with(&|s| s.pause_reason_present = true), 0, 0),
            None
        );
        assert_eq!(
            seconds_until_next_page(&with(&|s| s.page_duration_seconds = None), 0, 0),
            None
        );
        assert_eq!(
            seconds_until_next_page(&with(&|s| s.page_elapsed_seconds = None), 0, 0),
            None
        );
        // Exactly one page is still not auto-advanced.
        assert_eq!(seconds_until_next_page(&with(&|s| s.page_count = 0), 0, 0), None);
    }
}
