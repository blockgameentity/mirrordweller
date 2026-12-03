//! `useFeedNewTopRowKeys`, ported from
//! `src/features/feed/useFeedNewTopRowKeys.ts`.
//!
//! The rows that arrived at the top of the feed since the last render are
//! highlighted for a short while. The hook is a pair of effects; here it is one
//! small state machine, so the timing can be driven by a clock instead of a
//! render loop.

use std::collections::BTreeMap;

/// `NEW_ROW_FEEDBACK_MS`: how long a new row stays highlighted.
pub const NEW_ROW_FEEDBACK_MS: i64 = 1600;
/// `NEW_ROW_ANIMATION_LIMIT`: at most this many arrived rows animate at once.
pub const NEW_ROW_ANIMATION_LIMIT: usize = 6;

/// The highlight state the feed's list reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTopRows {
    previous: Vec<String>,
    reset_key: String,
    /// Each highlighted key with the moment its highlight ends.
    highlights: BTreeMap<String, i64>,
}

impl NewTopRows {
    /// A fresh tracker for a list opened at `reset_key`.
    #[must_use]
    pub fn new(reset_key: &str) -> Self {
        Self {
            previous: Vec::new(),
            reset_key: reset_key.to_owned(),
            highlights: BTreeMap::new(),
        }
    }

    /// One render's worth of rows, keyed by their ids, at `now_ms`.
    ///
    /// A changed `reset_key` starts over — the highlight set is cleared, as the
    /// hook clears its timers when the list is rebuilt. Otherwise the rows above
    /// the previous first row are the arrived ones, capped by
    /// [`NEW_ROW_ANIMATION_LIMIT`], and each gets [`NEW_ROW_FEEDBACK_MS`] of
    /// highlight.
    pub fn observe(&mut self, keys: &[String], reset_key: &str, now_ms: i64) {
        let next: Vec<String> = keys.iter().filter(|key| !key.is_empty()).cloned().collect();
        if self.reset_key != reset_key {
            self.reset_key = reset_key.to_owned();
            self.previous = next;
            self.highlights.clear();
            return;
        }
        let previous = std::mem::replace(&mut self.previous, next.clone());
        // The first observation, or an emptied list, has nothing to compare.
        if previous.is_empty() || next.is_empty() {
            return;
        }
        let Some(shift) = next.iter().position(|key| key == &previous[0]) else {
            // The old first row is gone, so nothing "arrived" in front of it.
            return;
        };
        if shift == 0 {
            return;
        }
        for key in next.iter().take(shift.min(NEW_ROW_ANIMATION_LIMIT)) {
            self.highlights.insert(key.clone(), now_ms + NEW_ROW_FEEDBACK_MS);
        }
    }

    /// Drops the highlights whose time is up; the hook's timer callbacks.
    pub fn expire(&mut self, now_ms: i64) {
        self.highlights.retain(|_, until| *until > now_ms);
    }

    /// Whether the row is still highlighted.
    #[must_use]
    pub fn is_new(&self, key: &str) -> bool {
        self.highlights.contains_key(key)
    }

    /// The highlighted keys, in row order.
    #[must_use]
    pub fn keys(&self) -> Vec<&str> {
        self.highlights.keys().map(String::as_str).collect()
    }

    /// `newCount`: how many rows the list would have to scroll to reach.
    #[must_use]
    pub fn count(&self) -> usize {
        self.highlights.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn the_first_observation_has_nothing_to_highlight() {
        let mut rows = NewTopRows::new("feed");
        rows.observe(&keys(&["a", "b"]), "feed", 0);
        assert_eq!(rows.count(), 0);
        // The second observation compares against it.
        rows.observe(&keys(&["c", "a", "b"]), "feed", 100);
        assert_eq!(rows.keys(), vec!["c"]);
        assert!(rows.is_new("c"));
        assert!(!rows.is_new("a"));
    }

    #[test]
    fn rows_above_the_previous_first_row_have_arrived() {
        let mut rows = NewTopRows::new("feed");
        rows.observe(&keys(&["b"]), "feed", 0);
        rows.observe(&keys(&["x", "y", "b"]), "feed", 10);
        assert_eq!(rows.keys(), vec!["x", "y"]);
        // A row appended below the first one is not new.
        rows.observe(&keys(&["x", "y", "b", "z"]), "feed", 20);
        assert!(!rows.is_new("z"));
        // A reordered list that loses the old first row highlights nothing.
        rows.observe(&keys(&["b", "a"]), "feed", 30);
        assert!(!rows.is_new("a"));
    }

    #[test]
    fn the_highlight_is_capped() {
        let mut rows = NewTopRows::new("feed");
        rows.observe(&keys(&["old"]), "feed", 0);
        let arrived: Vec<String> = (0..10).map(|index| format!("new-{index}")).collect();
        let mut next = arrived.clone();
        next.push("old".to_owned());
        rows.observe(&next, "feed", 0);
        assert_eq!(rows.count(), NEW_ROW_ANIMATION_LIMIT);
        assert!(rows.is_new("new-0"));
        assert!(!rows.is_new("new-9"));
    }

    #[test]
    fn a_highlight_ends_after_the_feedback_window() {
        let mut rows = NewTopRows::new("feed");
        rows.observe(&keys(&["b"]), "feed", 0);
        rows.observe(&keys(&["a", "b"]), "feed", 1_000);
        assert!(rows.is_new("a"));
        // A millisecond before the window closes it is still lit.
        rows.expire(1_000 + NEW_ROW_FEEDBACK_MS - 1);
        assert!(rows.is_new("a"));
        rows.expire(1_000 + NEW_ROW_FEEDBACK_MS);
        assert!(!rows.is_new("a"));
        assert_eq!(rows.count(), 0);
    }

    #[test]
    fn a_new_reset_key_clears_every_highlight() {
        let mut rows = NewTopRows::new("feed");
        rows.observe(&keys(&["b"]), "feed", 0);
        rows.observe(&keys(&["a", "b"]), "feed", 10);
        assert!(rows.is_new("a"));
        rows.observe(&keys(&["a", "b"]), "search", 20);
        assert_eq!(rows.count(), 0);
        // The list is re-baselined on the new key.
        rows.observe(&keys(&["c", "a", "b"]), "search", 30);
        assert_eq!(rows.keys(), vec!["c"]);
    }

    #[test]
    fn empty_keys_and_empty_lists_are_ignored() {
        let mut rows = NewTopRows::new("feed");
        // Blank ids are dropped before the comparison, as the hook filters them.
        rows.observe(&keys(&["", ""]), "feed", 0);
        rows.observe(&keys(&["a"]), "feed", 10);
        assert_eq!(rows.count(), 0);
        // An emptied list resets the baseline rather than highlighting.
        rows.observe(&keys(&[]), "feed", 20);
        rows.observe(&keys(&["z", "a"]), "feed", 30);
        assert_eq!(rows.count(), 0);
    }
}
