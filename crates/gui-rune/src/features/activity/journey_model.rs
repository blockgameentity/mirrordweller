//! The journey's paging and grouping, without any drawing.

use std::collections::HashSet;

use chrono::NaiveDate;
use vrcx_0_contracts::activity_page::{ActivityJourneyCompanion, ActivityJourneyVisit};

use super::model::{day_bounds, local_day, Density};

/// Days asked for at once.
pub const PAGE_DAYS: usize = 7;
const BRIEF_MS: i64 = 5 * 60_000;
/// Above this many people, strangers are not named.
const SMALL_INSTANCE: usize = 10;

pub type Range = Option<(NaiveDate, NaiveDate)>;

/// The `[from, to)` a range covers.
fn range_bounds(range: Range) -> (Option<i64>, Option<i64>) {
    let key = |day: NaiveDate| day.format("%Y-%m-%d").to_string();
    match range {
        Some((from, to)) => (
            day_bounds(&key(from)).map(|b| b.0),
            day_bounds(&key(to)).map(|b| b.1),
        ),
        None => (None, None),
    }
}

/// The recorded days inside the range, newest first.
pub fn days_in_range(days: &[String], range: Range) -> Vec<String> {
    let (from, to) = range_bounds(range);
    let mut out: Vec<String> = days
        .iter()
        .filter(|key| {
            day_bounds(key).is_some_and(|(start, end)| {
                from.is_none_or(|from| end > from) && to.is_none_or(|to| start < to)
            })
        })
        .cloned()
        .collect();
    out.sort_by(|a, b| b.cmp(a));
    out
}

/// The stretch of time the next page of days spans.
pub fn page_window(list: &[String], start: usize, range: Range) -> Option<(i64, i64)> {
    let page = &list[start.min(list.len())..(start + PAGE_DAYS).min(list.len())];
    let from = day_bounds(page.last()?)?.0;
    let to = day_bounds(page.first()?)?.1;
    let (low, high) = range_bounds(range);
    Some((low.map_or(from, |low| from.max(low)), high.map_or(to, |high| to.min(high))))
}

pub fn visit_key(visit: &ActivityJourneyVisit) -> String {
    format!("{}@{}", visit.location, visit.start_ms)
}

/// Adds a page, replacing visits already held, newest first.
pub fn merge(current: &mut Vec<ActivityJourneyVisit>, page: Vec<ActivityJourneyVisit>) {
    let fresh: HashSet<String> = page.iter().map(visit_key).collect();
    current.retain(|visit| !fresh.contains(&visit_key(visit)));
    current.extend(page);
    current.sort_by_key(|visit| std::cmp::Reverse(visit.start_ms));
}

/// Consecutive visits of one local day, as `(day, start, end)` into `visits`.
pub fn by_day(visits: &[ActivityJourneyVisit]) -> Vec<(String, usize, usize)> {
    let mut groups: Vec<(String, usize, usize)> = Vec::new();
    for (index, visit) in visits.iter().enumerate() {
        let day = local_day(visit.start_ms);
        match groups.last_mut() {
            Some(last) if last.0 == day => last.2 = index + 1,
            _ => groups.push((day, index, index + 1)),
        }
    }
    groups
}

#[derive(Debug)]
pub struct VisitView<'a> {
    pub duration_ms: i64,
    pub people: usize,
    /// Friends and favourites, always shown.
    pub close: Vec<&'a ActivityJourneyCompanion>,
    /// A few strangers of a small instance.
    pub strangers: Vec<&'a ActivityJourneyCompanion>,
    pub others: Vec<&'a ActivityJourneyCompanion>,
    /// Too little happened to deserve a full entry.
    pub brief: bool,
}

pub fn view<'a>(
    visit: &'a ActivityJourneyVisit,
    favorite: impl Fn(&str) -> bool,
    photos: i64,
    home: &str,
    density: Density,
) -> VisitView<'a> {
    let is_close = |p: &ActivityJourneyCompanion| {
        p.is_friend || (!p.user_id.is_empty() && favorite(&p.user_id))
    };
    let people = visit.companions.len();
    let (close, rest): (Vec<_>, Vec<_>) = visit.companions.iter().partition(|p| is_close(p));
    let named = if people <= SMALL_INSTANCE { density.limits().0.min(rest.len()) } else { 0 };
    let (strangers, others) = (rest[..named].to_vec(), rest[named..].to_vec());
    let duration_ms = (visit.end_ms - visit.start_ms).max(0);
    let brief = close.is_empty()
        && photos == 0
        && (duration_ms < BRIEF_MS || (!home.is_empty() && visit.world_id == home));
    VisitView { duration_ms, people, close, strangers, others, brief }
}

/// How many different worlds and friends a day had.
pub fn day_summary(
    visits: &[ActivityJourneyVisit],
    favorite: impl Fn(&str) -> bool,
) -> (usize, usize) {
    let mut worlds = HashSet::new();
    let mut friends = HashSet::new();
    for visit in visits {
        let world = if visit.world_id.is_empty() { &visit.location } else { &visit.world_id };
        worlds.insert(world.as_str());
        for person in &visit.companions {
            let id = person.user_id.as_str();
            if !id.is_empty() && (person.is_friend || favorite(id)) {
                friends.insert(id);
            }
        }
    }
    (worlds.len(), friends.len())
}
