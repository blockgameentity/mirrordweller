//! What an event says, and how events group into days, series and lanes.

use chrono::{DateTime, Local, NaiveDate, Timelike, Utc};
use serde_json::Value;

use crate::features::groups::host::str_of;
use crate::features::groupview::events_model as shared;
use crate::searchpage::replace_bio_symbols;

pub use crate::features::groupview::events_model::{Status, group_id, id};

pub fn title(event: &Value) -> String {
    let title = replace_bio_symbols(str_of(event, "title"));
    if title.trim().is_empty() {
        crate::i18n::display("dialog.group_calendar.event_card.untitled_event")
    } else {
        title
    }
}

pub fn description(event: &Value) -> String {
    replace_bio_symbols(str_of(event, "description"))
}

fn time(text: &str) -> Option<DateTime<Local>> {
    shared::time(text).map(|at| at.with_timezone(&Local))
}

pub fn starts(event: &Value) -> Option<DateTime<Local>> {
    time(str_of(event, "startsAt"))
}

/// The end, which is never before the start.
pub fn ends(event: &Value) -> Option<DateTime<Local>> {
    let start = starts(event)?;
    Some(time(str_of(event, "endsAt")).filter(|end| *end >= start).unwrap_or(start))
}

pub fn date(event: &Value) -> Option<NaiveDate> {
    starts(event).map(|at| at.date_naive())
}

pub fn status(event: &Value, now: DateTime<Local>) -> Option<Status> {
    shared::status(event, now.with_timezone(&Utc))
}

pub fn cancelled(event: &Value) -> bool {
    shared::cancelled(str_of(event, "title"))
}

pub fn clock(at: DateTime<Local>, hour12: bool) -> String {
    if !hour12 {
        return format!("{:02}:{:02}", at.hour(), at.minute());
    }
    let (pm, hour) = at.hour12();
    format!("{hour}:{:02} {}", at.minute(), if pm { "PM" } else { "AM" })
}

/// "20:00 - 22:00", with the dates when asked or when it spans days.
pub fn range(event: &Value, with_date: bool, hour12: bool) -> String {
    let (Some(start), Some(end)) = (starts(event), ends(event)) else {
        return String::new();
    };
    let stamp = |at: DateTime<Local>, dated: bool| {
        if dated {
            format!("{} {}", at.format("%a %m-%d"), clock(at, hour12))
        } else {
            clock(at, hour12)
        }
    };
    let from = stamp(start, with_date);
    if str_of(event, "endsAt").is_empty() {
        return from;
    }
    format!("{from} - {}", stamp(end, end.date_naive() != start.date_naive()))
}

/// "in 3 h", "in 2 d": how long until `at`.
pub fn until(at: DateTime<Local>, now: DateTime<Local>) -> String {
    let minutes = (at - now).num_minutes().max(0);
    // One unit is enough for something still to come.
    let whole = match minutes {
        0..60 => minutes,
        60..1440 => minutes / 60 * 60,
        _ => minutes / 1440 * 1440,
    };
    let text = crate::i18n::duration::text(whole * 60_000);
    crate::i18n::t("ui.groups.in_time", "in {time}").replace("{time}", &text)
}

/// Events in starting order.
#[must_use]
pub fn sorted<'a>(events: impl IntoIterator<Item = &'a Value>) -> Vec<&'a Value> {
    let mut rows: Vec<&Value> = events.into_iter().collect();
    rows.sort_by_key(|event| starts(event));
    rows
}

pub fn on_day(events: &[Value], day: NaiveDate) -> Vec<&Value> {
    sorted(events.iter().filter(|event| date(event) == Some(day)))
}

pub fn series_key(event: &Value) -> String {
    format!("{}:{}", group_id(event), str_of(event, "title").trim().to_lowercase())
}

/// Events of one group sharing a title are one repeating series.
pub fn series<'a>(events: &[&'a Value]) -> Vec<(String, Vec<&'a Value>)> {
    shared::series(events)
        .into_iter()
        .map(|rows| (rows.first().map_or_else(String::new, |event| series_key(event)), rows))
        .collect()
}

/// The first date of a series whose every date is the same weekday and time.
pub fn weekly(series: &[&Value]) -> Option<DateTime<Local>> {
    if series.len() < 2 {
        return None;
    }
    let slot = |at: DateTime<Local>| at.format("%w %H:%M").to_string();
    let first = starts(series[0])?;
    let same = series.iter().all(|event| starts(event).is_some_and(|at| slot(at) == slot(first)));
    same.then_some(first)
}

/// The date a series shows first: the next one not over, else the last.
pub fn current(series: &[&Value], now: DateTime<Local>) -> usize {
    shared::current(series, now.with_timezone(&Utc))
}
