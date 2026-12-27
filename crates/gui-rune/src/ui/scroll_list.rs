//! Lists that take in new rows while they are read.

use std::cell::RefCell;
use std::collections::HashSet;

use rune::{El, ScrollPos, ScrollSpec};

/// As far from its top as a list may be and still count as standing there.
const TOP: f32 = 1.0;

thread_local! {
    /// The lists that are scrolled off their top.
    static AWAY: RefCell<HashSet<String>> = RefCell::default();
}

fn away(key: &str) -> bool {
    AWAY.with(|away| away.borrow().contains(key))
}

fn note(key: &str, offset: f32) {
    AWAY.with(|away| {
        let mut away = away.borrow_mut();
        if offset <= TOP {
            away.remove(key);
        } else if !away.contains(key) {
            away.insert(key.to_owned());
        }
    });
}

pub trait ScrollList {
    /// Makes this the view of a list called `key`. Rows that come in above keep what is read
    /// in place, but at the top they push it down: there they would otherwise go unseen.
    #[must_use]
    fn scroll_list(self, key: &str) -> Self;
}

impl ScrollList for El {
    fn scroll_list(self, key: &str) -> Self {
        let name = key.to_owned();
        let view = self
            .scroll(ScrollSpec::default())
            .on_scroll_offset(move |at: ScrollPos| note(&name, at.offset[1]));
        if away(key) { view } else { view.no_scroll_anchor() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_away_from_its_top_until_it_is_back() {
        assert!(!away("list"));
        note("list", 40.0);
        assert!(away("list") && !away("other"));
        note("list", 0.5);
        assert!(!away("list"));
    }
}
