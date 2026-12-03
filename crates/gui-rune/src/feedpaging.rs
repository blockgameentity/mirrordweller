//! Feed paging and the live-merge scheduler, ported from
//! `src/features/feed/feedPaging.ts` and `feedLiveMergeScheduler.ts`.
//!
//! The store hands over rows in pages: a window keeps at most `maxRows`, from
//! whichever edge the reader is at, a cursor is the last row that carries a
//! source rank and id, and appending skips rows already present. The merge
//! scheduler coalesces bursts of store versions into one merge per window.

use crate::state::EntryRow;

/// `FEED_PAGE_SIZE`.
pub const FEED_PAGE_SIZE: usize = 80;
/// `FEED_LIVE_MERGE_WINDOW_MS`.
pub const FEED_LIVE_MERGE_WINDOW_MS: i64 = 250;

/// Which edge of the list the reader is at, which decides which end a window
/// keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Latest,
    Oldest,
}

/// `retainFeedRowWindow`: at most `max_rows`, taken from `edge`. A missing or
/// non-positive limit falls back to [`FEED_PAGE_SIZE`].
#[must_use]
pub fn retain_window(rows: Vec<EntryRow>, max_rows: Option<usize>, edge: Edge) -> Vec<EntryRow> {
    let limit = max_rows.filter(|limit| *limit > 0).unwrap_or(FEED_PAGE_SIZE);
    if rows.len() <= limit {
        return rows;
    }
    match edge {
        Edge::Latest => rows[..limit].to_vec(),
        Edge::Oldest => rows[rows.len() - limit..].to_vec(),
    }
}

/// `FeedCursor`: the (created, rank, id) tuple a page is fetched from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub created_at: String,
    pub source_rank: i64,
    pub row_id: i64,
}

/// `resolveFeedCursor`: a row without a timestamp or a numeric rank and id has
/// no cursor, so it can never be the page anchor.
#[must_use]
pub fn cursor_of(created_at: &str, source_rank: Option<i64>, row_id: Option<i64>) -> Option<Cursor> {
    let created_at = created_at.trim();
    if created_at.is_empty() {
        return None;
    }
    Some(Cursor {
        created_at: created_at.to_owned(),
        source_rank: source_rank?,
        row_id: row_id?,
    })
}

/// `resolveLastFeedCursor`: the last row that has a cursor, searching from the
/// bottom of the list up.
#[must_use]
pub fn last_cursor(rows: &[PagedRow]) -> Option<Cursor> {
    rows.iter()
        .rev()
        .find_map(|row| cursor_of(&row.created_at, row.source_rank, row.row_id))
}

/// The three fields a page anchor reads: the timestamp and, on a persisted
/// record, its source rank and row id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PagedRow {
    pub created_at: String,
    pub source_rank: Option<i64>,
    pub row_id: Option<i64>,
}

/// `appendUniqueFeedRows`: `next` joins `current`, skipping any row whose key is
/// already present.
#[must_use]
pub fn append_unique(mut current: Vec<EntryRow>, next: Vec<EntryRow>) -> Vec<EntryRow> {
    for row in next {
        if !current.contains(&row) {
            current.push(row);
        }
    }
    current
}

/// `createFeedLiveMergeScheduler`, as a clock-driven machine: the first
/// `schedule` merges at once and opens a window; further calls inside the window
/// only mark a merge pending, and `tick` runs that one merge when the window
/// closes and opens the next one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeScheduler {
    /// The window's end, when one is open.
    window_ends_at: Option<i64>,
    pending: bool,
    /// How many merges the scheduler has run, which is what the tests watch.
    merges: usize,
}

impl MergeScheduler {
    /// `schedule()`: merge now and open a window, or mark the merge pending.
    pub fn schedule(&mut self, now_ms: i64) {
        if self.window_ends_at.is_some() {
            self.pending = true;
            return;
        }
        self.merges += 1;
        self.window_ends_at = Some(now_ms + FEED_LIVE_MERGE_WINDOW_MS);
    }

    /// The timer callback: when the window has closed and a merge is pending, run
    /// it and open the next window.
    pub fn tick(&mut self, now_ms: i64) {
        let Some(ends_at) = self.window_ends_at else {
            return;
        };
        if now_ms < ends_at {
            return;
        }
        if !self.pending {
            // The window closes even with nothing pending, as `openWindow`
            // keeps rescheduling.
            self.window_ends_at = Some(now_ms + FEED_LIVE_MERGE_WINDOW_MS);
            return;
        }
        self.pending = false;
        self.merges += 1;
        self.window_ends_at = Some(now_ms + FEED_LIVE_MERGE_WINDOW_MS);
    }

    /// `cancel()`: close the window and forget the pending merge.
    pub fn cancel(&mut self) {
        self.window_ends_at = None;
        self.pending = false;
    }

    /// How many merges have run.
    #[must_use]
    pub fn merges(&self) -> usize {
        self.merges
    }

    /// Whether a merge is waiting for the window to close.
    #[must_use]
    pub fn is_pending(&self) -> bool {
        self.pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, created: &str) -> EntryRow {
        EntryRow {
            primary: key.to_owned(),
            secondary: String::new(),
            meta: created.to_owned(),
            kind: "GPS".to_owned(),
        }
    }

    fn paged(created: &str, source_rank: Option<i64>, row_id: Option<i64>) -> PagedRow {
        PagedRow {
            created_at: created.to_owned(),
            source_rank,
            row_id,
        }
    }

    #[test]
    fn a_window_keeps_the_edge_the_reader_is_at() {
        let rows: Vec<EntryRow> = (0..5)
            .map(|index| row(&format!("r{index}"), "2024-03-05"))
            .collect();
        let latest = retain_window(rows.clone(), Some(2), Edge::Latest);
        assert_eq!(latest[0].primary, "r0");
        assert_eq!(latest.len(), 2);
        let oldest = retain_window(rows.clone(), Some(2), Edge::Oldest);
        assert_eq!(oldest[0].primary, "r3");
        // A limit at or above the length keeps everything, untouched.
        assert_eq!(retain_window(rows.clone(), Some(5), Edge::Latest).len(), 5);
        assert_eq!(retain_window(rows, Some(9), Edge::Oldest).len(), 5);
        // A missing or zero limit falls back to the page size.
        let big: Vec<EntryRow> = (0..FEED_PAGE_SIZE + 3)
            .map(|index| row(&format!("r{index}"), "2024-03-05"))
            .collect();
        assert_eq!(retain_window(big.clone(), None, Edge::Latest).len(), FEED_PAGE_SIZE);
        assert_eq!(retain_window(big, Some(0), Edge::Latest).len(), FEED_PAGE_SIZE);
    }

    #[test]
    fn only_a_timestamped_row_with_its_rank_and_id_is_a_cursor() {
        let full = paged("2024-03-05T10:00:00Z", Some(1), Some(2));
        assert_eq!(
            last_cursor(std::slice::from_ref(&full)),
            Some(Cursor {
                created_at: "2024-03-05T10:00:00Z".to_owned(),
                source_rank: 1,
                row_id: 2
            })
        );
        // Missing any of the three means no cursor.
        assert!(cursor_of("", Some(1), Some(2)).is_none());
        assert!(cursor_of("  ", Some(1), Some(2)).is_none());
        assert!(cursor_of("2024-03-05", None, Some(2)).is_none());
        assert!(cursor_of("2024-03-05", Some(1), None).is_none());
        // A timestamp is trimmed, as the web build normalises the id.
        assert_eq!(
            cursor_of("  2024-03-05  ", Some(1), Some(2)).map(|c| c.created_at),
            Some("2024-03-05".to_owned())
        );
    }

    #[test]
    fn the_last_cursor_searches_from_the_bottom() {
        let rows = vec![
            paged("2024-03-05", Some(1), Some(1)),
            paged("2024-03-04", Some(2), Some(2)),
            paged("", None, None),
        ];
        assert_eq!(last_cursor(&rows).map(|c| c.row_id), Some(2));
        // Nothing with a cursor at all.
        assert!(last_cursor(&[]).is_none());
        assert!(last_cursor(&[paged("", None, None)]).is_none());
    }

    #[test]
    fn appending_skips_rows_already_present() {
        let current = vec![row("a", "t"), row("b", "t")];
        let next = vec![row("b", "t"), row("c", "t")];
        let merged = append_unique(current, next);
        let names: Vec<&str> = merged.iter().map(|row| row.primary.as_str()).collect();
        assert_eq!(names, vec!["a", "b", "c"]);
        // Nothing to add leaves the list as it was.
        let same = append_unique(vec![row("a", "t")], Vec::new());
        assert_eq!(same.len(), 1);
    }

    #[test]
    fn the_merge_scheduler_coalesces_a_burst_into_one_merge() {
        let mut scheduler = MergeScheduler::default();
        // The first schedule merges at once and opens a window.
        scheduler.schedule(0);
        assert_eq!(scheduler.merges(), 1);
        // Three more inside the window only mark one merge pending.
        scheduler.schedule(10);
        scheduler.schedule(20);
        scheduler.schedule(30);
        assert_eq!(scheduler.merges(), 1);
        assert!(scheduler.is_pending());
        // Before the window closes nothing happens.
        scheduler.tick(FEED_LIVE_MERGE_WINDOW_MS - 1);
        assert_eq!(scheduler.merges(), 1);
        // At the window's end the pending merge runs once.
        scheduler.tick(FEED_LIVE_MERGE_WINDOW_MS);
        assert_eq!(scheduler.merges(), 2);
        assert!(!scheduler.is_pending());
        // With nothing pending a tick still rolls the window over.
        scheduler.tick(FEED_LIVE_MERGE_WINDOW_MS * 2);
        assert_eq!(scheduler.merges(), 2);
        // A cancel forgets the pending merge and closes the window.
        scheduler.schedule(FEED_LIVE_MERGE_WINDOW_MS * 2 + 1);
        scheduler.schedule(FEED_LIVE_MERGE_WINDOW_MS * 2 + 2);
        assert!(scheduler.is_pending());
        scheduler.cancel();
        assert!(!scheduler.is_pending());
        // The cancelled window is closed, so a schedule merges immediately.
        scheduler.schedule(FEED_LIVE_MERGE_WINDOW_MS * 10);
        assert_eq!(scheduler.merges(), 3);
    }
}
