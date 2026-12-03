//! The feed list's expanded-row bookkeeping, ported from
//! `FeedVirtualListShell`'s `expandedRowKeys` state.
//!
//! Three rules: a press on a row toggles it, a rebuilt list (`resetKey` change)
//! collapses everything, and a render whose rows no longer contain an expanded
//! key drops it — so a row that scrolls out of the fetch window cannot stay
//! "open" invisibly.

use std::collections::BTreeSet;

/// The expanded keys and the reset key the list was last built with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpandedRows {
    keys: BTreeSet<String>,
    reset_key: String,
}

impl ExpandedRows {
    /// An empty set for the list opened at `reset_key`.
    #[must_use]
    pub fn new(reset_key: &str) -> Self {
        Self {
            keys: BTreeSet::new(),
            reset_key: reset_key.to_owned(),
        }
    }

    /// `toggleRow`: the key joins the set, or leaves it.
    pub fn toggle(&mut self, key: &str) {
        if !self.keys.remove(key) {
            self.keys.insert(key.to_owned());
        }
    }

    /// Whether the row is expanded.
    #[must_use]
    pub fn is_expanded(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    /// The expanded keys, in order.
    #[must_use]
    pub fn keys(&self) -> Vec<&str> {
        self.keys.iter().map(String::as_str).collect()
    }

    /// One render of the list: a changed reset key collapses everything,
    /// otherwise the keys whose rows are gone are dropped.
    pub fn observe(&mut self, row_keys: &[String], reset_key: &str) {
        if self.reset_key != reset_key {
            self.reset_key = reset_key.to_owned();
            self.keys.clear();
            return;
        }
        self.keys
            .retain(|key| row_keys.iter().any(|row| row == key));
    }
}

/// The two labels the virtual list shows at its edges.
pub const LATEST_LABEL: &str = "view.feed.columns.latest";
/// The "load older" label, shown while the older page is running.
pub const LOADING_OLDER_LABEL: &str = "view.feed.loading.loading_feed_rows";

/// The list's edge state: whether more rows exist below, whether the newest
/// ones are still unloaded, and whether the older page is running.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edges {
    pub has_more: bool,
    pub has_unloaded_latest: bool,
    pub loading_older: bool,
    pub new_count: usize,
}

impl Edges {
    /// Whether the "load older" affordance is on screen: there is more to fetch
    /// and nothing is already running.
    #[must_use]
    pub fn can_load_older(&self) -> bool {
        self.has_more && !self.loading_older
    }

    /// Whether the "reload latest" affordance is on screen.
    #[must_use]
    pub fn can_reload_latest(&self) -> bool {
        self.has_unloaded_latest
    }

    /// The newest-rows pill's text: the label and the count, or nothing when no
    /// rows arrived.
    #[must_use]
    pub fn new_count_label(&self) -> Option<String> {
        (self.new_count > 0).then(|| format!("{LATEST_LABEL} ({})", self.new_count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn a_press_toggles_the_row() {
        let mut rows = ExpandedRows::new("feed");
        assert!(!rows.is_expanded("a"));
        rows.toggle("a");
        assert!(rows.is_expanded("a"));
        rows.toggle("b");
        assert_eq!(rows.keys(), vec!["a", "b"]);
        rows.toggle("a");
        assert_eq!(rows.keys(), vec!["b"]);
        // Toggling twice returns to the empty set.
        rows.toggle("b");
        assert!(rows.keys().is_empty());
    }

    #[test]
    fn a_rebuilt_list_collapses_everything() {
        let mut rows = ExpandedRows::new("feed");
        rows.toggle("a");
        rows.observe(&keys(&["a"]), "search");
        assert!(rows.keys().is_empty());
        // The new key is the baseline from then on.
        rows.toggle("a");
        rows.observe(&keys(&["a"]), "search");
        assert!(rows.is_expanded("a"));
    }

    #[test]
    fn a_key_without_its_row_is_dropped() {
        let mut rows = ExpandedRows::new("feed");
        rows.toggle("a");
        rows.toggle("b");
        rows.observe(&keys(&["a"]), "feed");
        assert_eq!(rows.keys(), vec!["a"]);
        // An emptied list drops everything.
        rows.observe(&[], "feed");
        assert!(rows.keys().is_empty());
    }

    #[test]
    fn the_edges_gate_their_affordances() {
        let edges = Edges::default();
        assert!(!edges.can_load_older());
        assert!(!edges.can_reload_latest());
        assert!(edges.new_count_label().is_none());
        let edges = Edges {
            has_more: true,
            has_unloaded_latest: true,
            loading_older: true,
            new_count: 3,
        };
        // A running page hides the affordance rather than queueing another.
        assert!(!edges.can_load_older());
        assert!(edges.can_reload_latest());
        assert_eq!(
            edges.new_count_label().as_deref(),
            Some("view.feed.columns.latest (3)")
        );
        let edges = Edges { loading_older: false, ..edges };
        assert!(edges.can_load_older());
    }
}
