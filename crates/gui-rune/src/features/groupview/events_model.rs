//! Sorting a group's calendar into what is coming and what is over.

use chrono::{DateTime, Local, Utc};

use crate::i18n::dates;
use serde_json::Value;

use super::model::{first, str_of};

pub fn id(event: &Value) -> &str {
    first(event, &["id", "eventId"])
}

pub fn group_id(event: &Value) -> &str {
    let id = first(event, &["ownerId", "groupId"]);
    if id.is_empty() { str_of(&event["group"], "id") } else { id }
}

pub fn time(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|at| at.with_timezone(&Utc))
}

fn ends(event: &Value) -> Option<DateTime<Utc>> {
    time(first(event, &["endsAt", "startsAt"]))
}

fn starts(event: &Value) -> Option<DateTime<Utc>> {
    time(str_of(event, "startsAt"))
}

/// `(upcoming soonest first, past latest first)`.
pub fn split(events: &[Value], now: DateTime<Utc>) -> (Vec<&Value>, Vec<&Value>) {
    let (mut upcoming, mut past): (Vec<&Value>, Vec<&Value>) =
        events.iter().partition(|event| ends(event).is_some_and(|end| end >= now));
    upcoming.sort_by_key(|event| starts(event));
    past.sort_by_key(|event| std::cmp::Reverse(ends(event)));
    (upcoming, past)
}

/// Events sharing a title are one repeating series.
pub fn series<'a>(events: &[&'a Value]) -> Vec<Vec<&'a Value>> {
    let mut all: Vec<(String, Vec<&Value>)> = Vec::new();
    for &event in events {
        let key = format!("{}:{}", group_id(event), str_of(event, "title").trim().to_lowercase());
        match all.iter_mut().find(|(known, _)| *known == key) {
            Some((_, rows)) => rows.push(event),
            None => all.push((key, vec![event])),
        }
    }
    all.into_iter().map(|(_, rows)| rows).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Live,
    Upcoming,
    Ended,
}

pub fn status(event: &Value, now: DateTime<Utc>) -> Option<Status> {
    let start = starts(event)?;
    let end = time(str_of(event, "endsAt")).unwrap_or(start);
    Some(if now >= end {
        Status::Ended
    } else if now >= start {
        Status::Live
    } else {
        Status::Upcoming
    })
}

pub fn cancelled(title: &str) -> bool {
    let title = title.trim_start().trim_start_matches(['(', '[']).trim_start().to_lowercase();
    ["cancelled", "canceled"].iter().any(|word| {
        title.strip_prefix(word).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    })
}

fn local(at: DateTime<Utc>) -> DateTime<Local> {
    at.with_timezone(&Local)
}

/// "Sat 27 Dec 20:00 – 22:00", or just the times without the date.
pub fn range(event: &Value, with_date: bool) -> String {
    let Some(start) = starts(event).map(local) else {
        return String::new();
    };
    let dated = |at: DateTime<Local>| format!("{} {}", dates::short_day(at.date_naive()), crate::i18n::moment::clock(&at));
    let from = if with_date { dated(start) } else { crate::i18n::moment::clock(&start) };
    match time(str_of(event, "endsAt")).map(local) {
        Some(end) if end.date_naive() == start.date_naive() => format!("{from} – {}", crate::i18n::moment::clock(&end)),
        Some(end) => format!("{from} – {}", dated(end)),
        None => from,
    }
}

pub fn day(event: &Value) -> String {
    starts(event).map(|at| dates::short_day(local(at).date_naive())).unwrap_or_default()
}

/// The weekday of a series whose every date is the same day and time.
pub fn weekly(series: &[&Value]) -> Option<String> {
    if series.len() < 2 {
        return None;
    }
    let first = local(starts(series.first()?)?);
    let slot = |at: DateTime<Local>| at.format("%w %H:%M").to_string();
    series
        .iter()
        .all(|event| starts(event).is_some_and(|at| slot(local(at)) == slot(first)))
        .then(|| dates::weekday(first.date_naive()).to_owned())
}

/// The date a series shows first: the next one not over, else the last.
pub fn current(series: &[&Value], now: DateTime<Utc>) -> usize {
    series
        .iter()
        .position(|event| status(event, now) != Some(Status::Ended))
        .unwrap_or_else(|| series.len().saturating_sub(1))
}
