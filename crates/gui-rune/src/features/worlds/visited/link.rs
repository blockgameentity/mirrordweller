//! Opening Visited from elsewhere: at a person, a day or one visit.

use chrono::NaiveDate;
use rune::{TextEdit, Tx};

use super::model::Visit;
use super::{Visited, show};
use crate::state::{Route, State};

/// Where a link into Visited leads. An empty `user_id` is one's own history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// Someone's history, narrowed to what matches `search`.
    Person { user_id: String, name: String, search: String },
    Day { user_id: String, name: String, day: NaiveDate },
    /// The day `left_at_ms` falls on, with that stay in `location` open.
    Visit { user_id: String, name: String, location: String, left_at_ms: i64 },
}

/// Opens Visited as `link` says.
pub fn show_visit(s: &mut State, link: Link, tx: &mut Tx) {
    // As `opened` would, so it does not throw away what is set here.
    super::super::for_account(s);
    let me = s.store.me().to_owned();
    let (user_id, name, search, day, pending) = match link {
        Link::Person { user_id, name, search } => (user_id, name, search, None, None),
        Link::Day { user_id, name, day } => (user_id, name, String::new(), Some(day), None),
        Link::Visit { user_id, name, location, left_at_ms } => {
            let day = super::super::util::day_of(left_at_ms);
            (user_id, name, String::new(), day, Some((location, left_at_ms)))
        }
    };
    let old = &s.features.worlds.visited;
    let mut page = Visited {
        width: old.width,
        generation: old.generation,
        day_mode: day.is_some(),
        user_id: if user_id == me { String::new() } else { user_id },
        user_name: name,
        search: TextEdit::new(search),
        pending,
        ..Visited::default()
    };
    page.day.settings = old.day.settings;
    page.day.generation = old.day.generation;
    page.day.selected = day;
    s.features.worlds.visited = page;
    crate::shell::go(s, Route::InstanceHistory, tx);
}

/// Opens the visit a link asked for, once the day's rows are in.
pub(super) fn follow(s: &mut State) {
    let page = &mut s.features.worlds.visited;
    let Some((location, left_at_ms)) = page.pending.take() else { return };
    if let Some(visit) = nearest(&page.rows, &location, left_at_ms) {
        show(s, visit);
    }
}

/// The stay in `location` that ended closest to `left_at_ms`.
fn nearest(rows: &[Visit], location: &str, left_at_ms: i64) -> Option<Visit> {
    rows.iter()
        .filter(|visit| visit.location == location)
        .min_by_key(|visit| (visit.joined_ms() + visit.time.max(0) - left_at_ms).abs())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_opens_the_stay_that_ended_closest() {
        let visit = |at: &str, location: &str| Visit {
            created_at: at.to_owned(),
            location: location.to_owned(),
            time: 600_000,
            ..Visit::default()
        };
        let rows = [
            visit("2026-03-05T10:00:00Z", "wrld_a:1"),
            visit("2026-03-05T12:00:00Z", "wrld_a:1"),
            visit("2026-03-05T12:00:00Z", "wrld_b:1"),
        ];
        let at = super::super::super::util::ms("2026-03-05T12:09:00Z");
        assert_eq!(nearest(&rows, "wrld_a:1", at), Some(rows[1].clone()));
        assert_eq!(nearest(&rows, "wrld_c:1", at), None);
    }
}
