//! What a list asks the database for, and which live entries belong in it.

use chrono::{Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use vrcx_0_contracts::feed::{
    FeedCursorInput, FeedLatestQueryInput, FeedQueryMode, FeedRowsQueryInput, FeedSearchQueryInput,
};

use super::kind::Kind;
use super::row::Row;
use crate::backend::Host;

pub const PAGE_SIZE: usize = 80;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Query {
    pub user_id: String,
    pub kinds: Vec<Kind>,
    pub favorite_ids: Vec<String>,
    pub favorites_only: bool,
    pub scoped: Vec<String>,
    pub excluded: Vec<String>,
    pub location_hidden: Vec<String>,
    pub search: String,
    /// Local calendar days, `YYYY-MM-DD`, or empty.
    pub date_from: String,
    pub date_to: String,
    /// The column covers nobody, so there is nothing to ask for.
    pub nobody: bool,
}

/// One page back from the database.
pub struct Page {
    pub rows: Vec<Row>,
    pub cursor: Option<FeedCursorInput>,
    pub has_more: bool,
    /// Live entries up to this sequence are already in `rows`.
    pub max_sequence: i64,
}

/// The UTC instant a local day starts, or ends.
pub fn day_bound(day: &str, end: bool) -> String {
    let Ok(date) = NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d") else {
        return String::new();
    };
    let time = if end {
        date.and_hms_milli_opt(23, 59, 59, 999)
    } else {
        date.and_hms_milli_opt(0, 0, 0, 0)
    };
    time.and_then(|time| Local.from_local_datetime(&time).earliest())
        .map(|time| time.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true))
        .unwrap_or_default()
}

impl Query {
    /// A search lists everything that matches at once: no paging, no live rows.
    pub fn is_search(&self) -> bool {
        !self.search.trim().is_empty()
            || !self.scoped.is_empty()
            || !self.date_from.is_empty()
            || !self.date_to.is_empty()
    }

    fn filters(&self) -> Vec<vrcx_0_contracts::feed::FeedFilter> {
        self.kinds.iter().map(|kind| kind.filter()).collect()
    }

    /// Whether a live entry belongs in this list.
    pub fn matches(&self, row: &Row) -> bool {
        let Some(kind) = row.kind else {
            return false;
        };
        if self.nobody || (!row.owner_user_id.is_empty() && row.owner_user_id != self.user_id) {
            return false;
        }
        if !self.kinds.is_empty() && !self.kinds.contains(&kind) {
            return false;
        }
        let user = &row.user_id;
        if self.favorites_only && !self.favorite_ids.contains(user) {
            return false;
        }
        if !self.scoped.is_empty() && !self.scoped.contains(user) {
            return false;
        }
        if !user.is_empty() && self.excluded.contains(user) {
            return false;
        }
        !(kind == Kind::Gps && self.location_hidden.contains(user))
    }

    /// The newest page, or every match when this is a search.
    pub fn first(&self, host: &Host, search_limit: usize) -> Result<Page, String> {
        let data = host.local_data();
        data.ensure_user_tables(self.user_id.clone()).map_err(|error| error.to_string())?;
        let all = |rows: Vec<Row>| Page { rows, cursor: None, has_more: false, max_sequence: 0 };
        if !self.search.trim().is_empty() || !self.date_from.is_empty() || !self.date_to.is_empty() {
            let rows = data
                .query_feed_search(FeedSearchQueryInput {
                    user_id: self.user_id.clone(),
                    search: self.search.trim().to_owned(),
                    filters: self.filters(),
                    favorite_user_ids: self.favorite_ids.clone(),
                    scoped_user_ids: self.scoped.clone(),
                    excluded_user_ids: self.excluded.clone(),
                    location_hidden_user_ids: self.location_hidden.clone(),
                    favorites_only: self.favorites_only,
                    date_from: day_bound(&self.date_from, false),
                    date_to: day_bound(&self.date_to, true),
                    max_rows: search_limit as i64,
                })
                .map_err(|error| error.to_string())?;
            return Ok(all(rows.into_iter().map(Row::from_output).collect()));
        }
        if !self.scoped.is_empty() {
            return self.older(host, search_limit, None).map(all);
        }
        let result = data
            .query_feed_latest(FeedLatestQueryInput {
                user_id: self.user_id.clone(),
                filters: self.filters(),
                favorite_user_ids: self.favorite_ids.clone(),
                scoped_user_ids: Vec::new(),
                excluded_user_ids: self.excluded.clone(),
                location_hidden_user_ids: self.location_hidden.clone(),
                favorites_only: self.favorites_only,
                max_rows: PAGE_SIZE as i64,
            })
            .map_err(|error| error.to_string())?;
        Ok(Page {
            has_more: result.persisted_has_more && result.persisted_cursor.is_some(),
            cursor: result.persisted_cursor,
            max_sequence: result.max_sequence,
            rows: result.rows.into_iter().map(Row::from_output).collect(),
        })
    }

    /// Stored entries before `cursor`.
    pub fn older(
        &self,
        host: &Host,
        max: usize,
        cursor: Option<FeedCursorInput>,
    ) -> Result<Vec<Row>, String> {
        // An empty list of favourites means "no filter" to this query.
        if self.favorites_only && self.favorite_ids.is_empty() {
            return Ok(Vec::new());
        }
        host.local_data()
            .feed_rows_query(FeedRowsQueryInput {
                user_id: self.user_id.clone(),
                mode: FeedQueryMode::Lookup,
                search: String::new(),
                filters: self.filters(),
                vip_list: self.favorite_ids.clone(),
                scoped_user_ids: self.scoped.clone(),
                excluded_user_ids: self.excluded.clone(),
                location_hidden_user_ids: self.location_hidden.clone(),
                max_entries: max as i64,
                date_from: String::new(),
                date_to: String::new(),
                cursor,
            })
            .map(|rows| rows.into_iter().map(Row::from_output).collect())
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: Kind, user: &str) -> Row {
        Row { kind: Some(kind), user_id: user.into(), ..Row::default() }
    }

    #[test]
    fn live_entries_follow_the_filters_and_hidden_people() {
        let query = Query {
            user_id: "me".into(),
            kinds: vec![Kind::Gps, Kind::Bio],
            location_hidden: vec!["usr_h".into()],
            ..Query::default()
        };
        assert!(query.matches(&row(Kind::Gps, "usr_a")));
        assert!(!query.matches(&row(Kind::Status, "usr_a")));
        assert!(!query.matches(&row(Kind::Gps, "usr_h")));
        assert!(query.matches(&row(Kind::Bio, "usr_h")));
        let other = Row { owner_user_id: "else".into(), ..row(Kind::Gps, "usr_a") };
        assert!(!query.matches(&other));
    }

    #[test]
    fn favourites_only_drops_everyone_else() {
        let query = Query {
            favorites_only: true,
            favorite_ids: vec!["usr_f".into()],
            ..Query::default()
        };
        assert!(query.matches(&row(Kind::Gps, "usr_f")));
        assert!(!query.matches(&row(Kind::Gps, "usr_a")));
    }

    #[test]
    fn a_day_bound_needs_a_real_day() {
        assert!(day_bound("2026-02-30", false).is_empty());
        assert!(day_bound("2026-03-01", false) < day_bound("2026-03-01", true));
    }
}
