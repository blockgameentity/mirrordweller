//! What has been chosen so far and the range it makes.

use chrono::{Datelike, Days, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use rune::TextEdit;

use super::month::month_of;

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Offers times, kept to steps of this many minutes; `None` is days only.
    pub step: Option<u32>,
    /// The most days the end may lie after the start, as react-day-picker's
    /// `max` counts them.
    pub max_days: Option<u64>,
    pub presets: bool,
    /// Sunday is 0, as the stored preference counts it.
    pub week_starts_on: u32,
}

/// A chosen range in local time. Without times it covers whole days.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Range {
    pub from: Option<NaiveDateTime>,
    pub to: Option<NaiveDateTime>,
}

/// Why what is written does not make a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Day,
    Time,
    TooLong,
}

#[derive(Debug, Clone, Default)]
pub struct Picker {
    /// The first day of the month on screen.
    pub month: NaiveDate,
    /// The day the arrow keys are on, once one has been pressed.
    pub cursor: Option<NaiveDate>,
    pub from: TextEdit,
    pub to: TextEdit,
    pub from_time: TextEdit,
    pub to_time: TextEdit,
}

/// A typed day; `/` and `.` do as well as `-`.
pub fn parse_day(text: &str) -> Option<NaiveDate> {
    let day = NaiveDate::parse_from_str(&text.trim().replace(['/', '.'], "-"), "%Y-%m-%d").ok()?;
    // A year still being typed is not one yet.
    (day.year() >= 1000).then_some(day)
}

pub fn day_text(day: Option<NaiveDate>) -> String {
    day.map(|day| day.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

/// The instant a local time names.
pub fn local_ms(at: NaiveDateTime) -> Option<i64> {
    Local.from_local_datetime(&at).earliest().map(|at| at.timestamp_millis())
}

/// Empty is `Ok(None)`.
fn read<T>(edit: &TextEdit, parse: impl Fn(&str) -> Option<T>, fault: Fault) -> Result<Option<T>, Fault> {
    let text = edit.text.trim();
    if text.is_empty() { Ok(None) } else { parse(text).map(Some).ok_or(fault) }
}

fn clock(edit: &TextEdit) -> Result<Option<NaiveTime>, Fault> {
    read(edit, |text| NaiveTime::parse_from_str(text, "%H:%M").ok(), Fault::Time)
}

impl Picker {
    pub fn new(range: Range, options: Options) -> Self {
        let time = |at: Option<NaiveDateTime>| {
            let text = at.zip(options.step).map(|(at, step)| {
                let minute = at.minute() / step.max(1) * step.max(1);
                format!("{:02}:{minute:02}", at.hour())
            });
            TextEdit::new(text.unwrap_or_default())
        };
        let shown = range.from.or(range.to).map_or_else(|| Local::now().date_naive(), |at| at.date());
        Self {
            month: month_of(shown),
            cursor: None,
            from: TextEdit::new(day_text(range.from.map(|at| at.date()))),
            to: TextEdit::new(day_text(range.to.map(|at| at.date()))),
            from_time: time(range.from),
            to_time: time(range.to),
        }
    }

    fn set(&mut self, from: Option<NaiveDate>, to: Option<NaiveDate>) {
        self.from = TextEdit::new(day_text(from));
        self.to = TextEdit::new(day_text(to));
    }

    /// The first press starts a range, the second ends it, a third starts
    /// over. A second press past the limit starts over too, as React does.
    pub fn pick(&mut self, day: NaiveDate, max_days: Option<u64>) {
        match (parse_day(&self.from.text), parse_day(&self.to.text)) {
            (Some(start), None) => {
                let (from, to) = (day.min(start), day.max(start));
                if max_days.is_some_and(|max| (to - from).num_days() as u64 > max) {
                    self.set(Some(day), None);
                } else {
                    self.set(Some(from), Some(to));
                }
            }
            _ => self.set(Some(day), None),
        }
    }

    /// The last `days` days up to and including `today`.
    pub fn preset(&mut self, days: u64, today: NaiveDate) {
        let from = today.checked_sub_days(Days::new(days.saturating_sub(1))).unwrap_or(today);
        self.set(Some(from), Some(today));
        self.from_time = TextEdit::default();
        self.to_time = TextEdit::default();
        self.month = month_of(today);
    }

    /// Shows the month of a day that was just typed.
    pub fn follow(&mut self, typed_end: bool) {
        if let Some(day) = parse_day(if typed_end { &self.to.text } else { &self.from.text }) {
            self.month = month_of(day);
        }
    }

    /// Moves the keyboard's day, never past `today`.
    pub fn move_cursor(&mut self, days: i64, today: NaiveDate) {
        let start = self.cursor.unwrap_or_else(|| {
            parse_day(&self.from.text)
                .filter(|day| month_of(*day) == self.month)
                .unwrap_or_else(|| if month_of(today) == self.month { today } else { self.month })
        });
        // The first press only shows where the keyboard is.
        let next = match self.cursor {
            None => start,
            Some(_) => chrono::Duration::try_days(days)
                .and_then(|by| start.checked_add_signed(by))
                .unwrap_or(start),
        };
        let next = next.min(today);
        self.cursor = Some(next);
        self.month = month_of(next);
    }

    pub fn range(&self, options: Options) -> Result<Range, Fault> {
        let day = |edit| read(edit, parse_day, Fault::Day);
        let (from, to) = (day(&self.from)?, day(&self.to)?);
        let timed = options.step.is_some();
        let step = options.step.unwrap_or(1).max(1);
        let (from_time, to_time) =
            if timed { (clock(&self.from_time)?, clock(&self.to_time)?) } else { (None, None) };
        let mut start = from.map(|day| (day, from_time));
        // With times a single day is the whole range, as React's picker reads it.
        let mut end = to.or(from.filter(|_| timed)).map(|day| (day, to_time));
        let order = |(day, time): (NaiveDate, Option<NaiveTime>), fallback| {
            day.and_time(time.unwrap_or(fallback))
        };
        let late = NaiveTime::from_hms_opt(23, 59, 0).unwrap_or_default();
        if let (Some(a), Some(b)) = (start, end) {
            if order(a, NaiveTime::MIN) > order(b, late) {
                (start, end) = (Some(b), Some(a));
            }
            let span = (end.map_or(a.0, |it| it.0) - start.map_or(a.0, |it| it.0)).num_days();
            if options.max_days.is_some_and(|max| span as u64 > max) {
                return Err(Fault::TooLong);
            }
        }
        // Times are kept to the step, and the end takes its whole slot.
        let snap = |at: NaiveTime| (at.hour(), at.minute() / step * step);
        let from = start.and_then(|(day, time)| {
            let (hour, minute) = snap(time.unwrap_or(NaiveTime::MIN));
            day.and_hms_opt(hour, minute, 0)
        });
        let to = end.and_then(|(day, time)| {
            let (hour, minute) = snap(time.unwrap_or(late));
            day.and_hms_milli_opt(hour, (minute + step - 1).min(59), 59, 999)
        });
        Ok(Range { from, to })
    }
}

/// For pages that keep their ends as `YYYY-MM-DD`, empty where open.
impl Picker {
    pub fn for_days(from: &str, to: &str, options: Options) -> Self {
        let at = |day: &str| parse_day(day).and_then(|day| day.and_hms_opt(0, 0, 0));
        Self::new(Range { from: at(from), to: at(to) }, options)
    }
}

impl Range {
    pub fn days(self) -> (String, String) {
        let text = |at: Option<NaiveDateTime>| day_text(at.map(|at| at.date()));
        (text(self.from), text(self.to))
    }
}

/// What a button says for the chosen days; `None` while none are chosen.
pub fn days_label(from: &str, to: &str) -> Option<String> {
    let end = |day: &str| match parse_day(day) {
        Some(day) => crate::i18n::moment::day(day),
        None => "…".to_owned(),
    };
    (!from.is_empty() || !to.is_empty()).then(|| format!("{} – {}", end(from), end(to)))
}
