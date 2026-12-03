//! `src/services/toolRecentService.ts` and the recent-boop list from
//! `src/services/boopRecentService.ts`: the pure part of both — the ordered,
//! de-duplicated, capped list each one keeps.

/// `RECENT_TOOLS_LIMIT`: how many recently opened tools are remembered.
pub const RECENT_TOOLS_LIMIT: usize = 3;

/// `recentToolsConfigKey`, which the repository stores the list under.
pub const RECENT_TOOLS_CONFIG_KEY: &str = "VRCX_toolsRecentList";

/// `RECENT_BOOP_EMOJIS_LIMIT`.
pub const RECENT_BOOP_EMOJIS_LIMIT: usize = 10;

/// `RECENT_BOOP_EMOJIS_CONFIG_KEY`.
pub const RECENT_BOOP_EMOJIS_CONFIG_KEY: &str = "VRCX_boopRecentEmojis";

/// The recency list: most recent first, no repeats, capped. `record` is what
/// `recordRecentToolOpen` does to the stored list, and what the boop service
/// does to its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentList {
    entries: Vec<String>,
    limit: usize,
}

impl RecentList {
    /// A list with a cap, from values in any order. Later duplicates are
    /// dropped rather than moved, matching `normalizeRecentToolKeys`.
    #[must_use]
    pub fn new<I, S>(limit: usize, values: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut entries: Vec<String> = Vec::new();
        for value in values {
            let value = value.as_ref().to_owned();
            if value.is_empty() || entries.contains(&value) {
                continue;
            }
            entries.push(value);
        }
        entries.truncate(limit);
        Self { entries, limit }
    }

    /// `parseRecentToolKeys`: the stored JSON array, or nothing when it is not
    /// one. An empty string is the source's default `'[]'`.
    #[must_use]
    pub fn parse(limit: usize, stored: &str) -> Self {
        let stored = if stored.is_empty() { "[]" } else { stored };
        let Ok(values) = crate::jsonio::decode_string_array(stored) else {
            return Self::new(limit, Vec::<String>::new());
        };
        Self::new(limit, values)
    }

    /// The entries, most recent first.
    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Record an open: the key moves to the front, keeping the rest of the
    /// order and the cap. An empty key changes nothing, which is the guard the
    /// tool service has.
    pub fn record(&mut self, key: &str) {
        if key.is_empty() {
            return;
        }
        self.entries.retain(|entry| entry != key);
        self.entries.insert(0, key.to_owned());
        self.entries.truncate(self.limit);
    }

    /// Whether the list holds a key. A full list drops the least recent one.
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.entries.iter().any(|entry| entry == key)
    }

    /// The cap this list keeps.
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_list_drops_repeats_and_empties_and_keeps_the_order() {
        let list = RecentList::new(3, ["b", "a", "b", "", "c", "d"]);
        assert_eq!(list.entries(), ["b", "a", "c"]);
        assert_eq!(list.limit(), 3);
        let empty = RecentList::new(RECENT_TOOLS_LIMIT, Vec::<String>::new());
        assert!(empty.entries().is_empty());
    }

    #[test]
    fn recording_moves_the_key_to_the_front_and_drops_the_tail() {
        let mut list = RecentList::new(3, ["b", "a"]);
        list.record("c");
        assert_eq!(list.entries(), ["c", "b", "a"]);
        // A fourth open drops the least recent entry.
        list.record("d");
        assert_eq!(list.entries(), ["d", "c", "b"]);
        // Re-opening an existing key moves it without duplicating it.
        list.record("b");
        assert_eq!(list.entries(), ["b", "d", "c"]);
    }

    #[test]
    fn an_empty_key_is_ignored_and_the_limits_are_the_source_ones() {
        let mut list = RecentList::new(RECENT_TOOLS_LIMIT, ["a"]);
        list.record("");
        assert_eq!(list.entries(), ["a"]);
        assert!(list.contains("a"));
        assert!(!list.contains(""));
        assert!(!list.contains("b"));
        assert_eq!(RECENT_TOOLS_LIMIT, 3);
        assert_eq!(RECENT_BOOP_EMOJIS_LIMIT, 10);
        assert_eq!(RECENT_TOOLS_CONFIG_KEY, "VRCX_toolsRecentList");
        assert_eq!(RECENT_BOOP_EMOJIS_CONFIG_KEY, "VRCX_boopRecentEmojis");
    }

    #[test]
    fn parsing_an_unreadable_or_missing_value_yields_an_empty_list() {
        assert!(RecentList::parse(RECENT_TOOLS_LIMIT, "[]").entries().is_empty());
        assert!(RecentList::parse(RECENT_TOOLS_LIMIT, "").entries().is_empty());
        assert!(RecentList::parse(RECENT_TOOLS_LIMIT, "not json").entries().is_empty());
        assert!(RecentList::parse(RECENT_TOOLS_LIMIT, "{}").entries().is_empty());
        assert_eq!(
            RecentList::parse(RECENT_TOOLS_LIMIT, r#"["a","b","a","c","d"]"#).entries(),
            ["a", "b", "c"]
        );
    }
}

