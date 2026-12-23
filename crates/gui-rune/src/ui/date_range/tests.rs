use chrono::{NaiveDate, NaiveDateTime, Timelike};
use rune::TextEdit;

use super::model::Fault;
use super::*;

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, d).unwrap_or_default()
}

fn at(d: u32, hour: u32, minute: u32) -> NaiveDateTime {
    day(d).and_hms_opt(hour, minute, 0).unwrap_or_default()
}

const DAYS: Options = Options { step: None, max_days: None, presets: false, week_starts_on: 1 };
const TIMED: Options = Options { step: Some(1), ..DAYS };
const WEEK: Options = Options { step: Some(15), max_days: Some(7), ..DAYS };

fn typed(from: &str, to: &str) -> Picker {
    Picker {
        from: TextEdit::new(from.to_owned()),
        to: TextEdit::new(to.to_owned()),
        ..Picker::default()
    }
}

fn days(picker: &Picker, options: Options) -> (String, String) {
    let range = picker.range(options).unwrap_or_default();
    (day_text(range.from.map(|at| at.date())), day_text(range.to.map(|at| at.date())))
}

fn pair(from: &str, to: &str) -> (String, String) {
    (from.to_owned(), to.to_owned())
}

#[test]
fn two_presses_make_a_range_in_either_order() {
    let mut picker = Picker::default();
    picker.pick(day(9), None);
    picker.pick(day(2), None);
    assert_eq!(days(&picker, DAYS), pair("2026-03-02", "2026-03-09"));
    picker.pick(day(5), None);
    assert_eq!(days(&picker, DAYS), pair("2026-03-05", ""));
    // With times one day is the whole range.
    assert_eq!(days(&picker, TIMED), pair("2026-03-05", "2026-03-05"));
}

#[test]
fn a_timed_range_covers_both_whole_days() {
    let mut picker = Picker::default();
    picker.pick(day(9), None);
    picker.pick(day(2), None);
    let range = picker.range(TIMED).unwrap_or_default();
    assert_eq!(range.from, Some(at(2, 0, 0)));
    assert_eq!(range.to.map(|it| (it.date(), it.hour(), it.minute(), it.second())), Some((day(9), 23, 59, 59)));
    picker.from_time = TextEdit::new("25:00".to_owned());
    assert_eq!(picker.range(TIMED), Err(Fault::Time));
}

#[test]
fn times_are_held_to_the_step_and_ordered() {
    let mut picker = typed("2026-03-02", "");
    picker.from_time = TextEdit::new("18:40".to_owned());
    picker.to_time = TextEdit::new("09:07".to_owned());
    let range = picker.range(WEEK).unwrap_or_default();
    assert_eq!(range.from, Some(at(2, 9, 0)));
    assert_eq!(range.to.map(|it| (it.hour(), it.minute())), Some((18, 44)));
    let shown = Picker::new(Range { from: Some(at(2, 9, 7)), to: Some(at(3, 23, 59)) }, WEEK);
    assert_eq!((shown.from_time.text.as_str(), shown.to_time.text.as_str()), ("09:00", "23:45"));
}

#[test]
fn the_limit_counts_as_reacts_does() {
    let mut picker = Picker::default();
    picker.pick(day(2), Some(7));
    picker.pick(day(9), Some(7));
    assert_eq!(days(&picker, WEEK), pair("2026-03-02", "2026-03-09"));
    picker.pick(day(20), Some(7));
    picker.pick(day(2), Some(7));
    assert_eq!(days(&picker, WEEK), pair("2026-03-02", "2026-03-02"));
    assert_eq!(typed("2026-03-02", "2026-03-10").range(WEEK), Err(Fault::TooLong));
}

#[test]
fn typed_days_are_read_and_ordered() {
    let read = |from: &str, to: &str| typed(from, to).range(DAYS).map(|_| days(&typed(from, to), DAYS));
    assert_eq!(read("2026/3/9", " 2026.03.02 "), Ok(pair("2026-03-02", "2026-03-09")));
    assert_eq!(read("", "2026-03-02"), Ok(pair("", "2026-03-02")));
    assert_eq!(read("2026-13-01", ""), Err(Fault::Day));
    assert_eq!(read("soon", ""), Err(Fault::Day));
    assert_eq!(read("202-03-01", ""), Err(Fault::Day));
}

#[test]
fn arrows_move_the_day_and_stop_at_today() {
    let mut picker = typed("2026-03-02", "");
    picker.month = day(1);
    picker.move_cursor(-7, day(20));
    assert_eq!(picker.cursor, Some(day(2)));
    picker.move_cursor(-7, day(20));
    assert_eq!(picker.cursor, NaiveDate::from_ymd_opt(2026, 2, 23));
    assert_eq!(Some(picker.month), NaiveDate::from_ymd_opt(2026, 2, 1));
    picker.move_cursor(70, day(20));
    assert_eq!(picker.cursor, Some(day(20)));
}

#[test]
fn a_preset_ends_today() {
    let mut picker = Picker::default();
    picker.preset(7, day(20));
    assert_eq!(days(&picker, DAYS), pair("2026-03-14", "2026-03-20"));
}
