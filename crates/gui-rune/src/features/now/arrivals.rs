//! When friends got where they are, for those who were already there when the
//! app started: the feed's record of their last move, if it saw one.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use vrcx_0_contracts::feed::{FeedFilter, FeedQueryMode, FeedRowOutput, FeedRowsQueryInput};

use crate::state::State;

static NEXT_ARRIVALS_REV: AtomicU64 = AtomicU64::new(1);

fn next_arrivals_rev() -> u64 {
    NEXT_ARRIVALS_REV.fetch_add(1, Ordering::Relaxed)
}

/// Friend id to (location, since).
#[derive(Debug, Clone)]
pub struct Arrivals {
    pub known: HashMap<String, (String, i64)>,
    asked: HashSet<(String, String)>,
    pub revision: u64,
}

impl Default for Arrivals {
    fn default() -> Self {
        Self { known: HashMap::new(), asked: HashSet::new(), revision: next_arrivals_rev() }
    }
}

impl Arrivals {
    pub fn touch(&mut self) {
        self.revision = next_arrivals_rev();
    }
}

/// Looks up the friends whose place has no known start, once per place.
pub fn load(s: &mut State) {
    let now = &s.features.now;
    let wanted: Vec<(String, String)> = s
        .store
        .roster
        .friends
        .values()
        .filter_map(|friend| Some((friend.id.clone(), friend.instance()?.to_owned())))
        .filter(|(id, location)| {
            !now.live.times.get(id).is_some_and(|(at, since)| at == location && since.is_some())
        })
        .filter(|key| !now.arrivals.asked.contains(key))
        .collect();
    let me = s.store.me().to_owned();
    if wanted.is_empty() || me.is_empty() {
        return;
    }
    s.features.now.arrivals.asked.extend(wanted.iter().cloned());
    let ids = wanted.iter().map(|(id, _)| id.clone()).collect();
    s.backend.blocking(
        "app__feed_rows_query",
        move |host| {
            host.local_data()
                .feed_rows_query(FeedRowsQueryInput {
                    user_id: me,
                    mode: FeedQueryMode::Lookup,
                    search: String::new(),
                    filters: vec![FeedFilter::Gps, FeedFilter::Online, FeedFilter::Offline],
                    vip_list: Vec::new(),
                    scoped_user_ids: ids,
                    excluded_user_ids: Vec::new(),
                    location_hidden_user_ids: Vec::new(),
                    max_entries: 1000,
                    date_from: String::new(),
                    date_to: String::new(),
                    cursor: None,
                })
                .map_err(|error| error.to_string())
        },
        move |s, result, _| match result {
            Ok(rows) => {
                let entries = found(rows, wanted);
                if !entries.is_empty() {
                    crate::shell::arrived(s, &entries);
                    s.features.now.arrivals.known.extend(entries);
                    s.features.now.arrivals.touch();
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Who the feed says got where they are now, and when. `rows` are newest first,
/// and only a friend's latest move says anything: an older one into the same
/// place was followed by leaving it, for another or for good.
fn found(
    rows: Vec<FeedRowOutput>,
    wanted: Vec<(String, String)>,
) -> Vec<(String, (String, i64))> {
    let mut latest = HashMap::new();
    for row in rows {
        let Some(user) = row.user_id else { continue };
        // Going offline names the place they left.
        let to = row.location.filter(|_| row.r#type.as_deref() != Some("Offline"));
        latest.entry(user).or_insert((to, row.created_at));
    }
    wanted
        .into_iter()
        .filter_map(|(id, location)| {
            let (at, created) = latest.get(&id)?;
            let since = crate::feedtime::parse_timestamp(created.as_deref()?)?;
            (at.as_deref() == Some(location.as_str())).then_some((id, (location, since)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(user: &str, to: &str, at: &str) -> FeedRowOutput {
        FeedRowOutput {
            user_id: Some(user.to_owned()),
            location: Some(to.to_owned()),
            created_at: Some(at.to_owned()),
            ..FeedRowOutput::default()
        }
    }

    #[test]
    fn the_latest_move_gives_the_start_only_for_the_place_they_are_still_in() {
        let rows = vec![
            moved("usr_here", "wrld_a:1", "2026-12-22T10:00:00.000Z"),
            // Newer move elsewhere: the older one into wrld_a no longer counts.
            moved("usr_moved", "wrld_b:2", "2026-12-22T09:00:00.000Z"),
            moved("usr_moved", "wrld_a:1", "2026-12-22T08:00:00.000Z"),
            FeedRowOutput {
                r#type: Some("Offline".to_owned()),
                ..moved("usr_left", "wrld_a:1", "2026-12-22T07:00:00.000Z")
            },
            moved("usr_left", "wrld_a:1", "2026-12-22T06:00:00.000Z"),
        ];
        let wanted = ["usr_here", "usr_moved", "usr_left", "usr_unseen"]
            .map(|id| (id.to_owned(), "wrld_a:1".to_owned()))
            .to_vec();
        let since = crate::feedtime::parse_timestamp("2026-12-22T10:00:00.000Z").unwrap();
        assert_eq!(
            found(rows, wanted),
            vec![("usr_here".to_owned(), ("wrld_a:1".to_owned(), since))]
        );
    }
}
