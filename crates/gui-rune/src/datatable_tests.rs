//! Tests moved out of `datatable.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn column(id: &str, size: f32) -> SizedColumn {
    SizedColumn {
        id: id.to_owned(),
        size,
    }
}

#[test]
fn the_style_constants_are_the_web_strings() {
    assert_eq!(EMPTY_VALUE, "—");
    assert_eq!(PRIMARY_CELL_CLASS, "font-medium");
    assert_eq!(NUMERIC_CELL_CLASS, "font-normal tabular-nums text-right");
    assert!(ROW_CLASS.contains("data-[state=selected]"));
    assert!(STICKY_ACTION_CELL_CLASS.contains("sticky right-0"));
    assert_eq!(COLUMN_SIZING_ROOT_ATTRIBUTE, "data-column-sizing-root");
    assert_eq!(ColumnDnd::default(), ColumnDnd { enabled: false, items: Vec::new(), has_table_store: false });
}

#[test]
fn size_vars_sanitise_ids_but_keep_dashes_and_underscores() {
    assert_eq!(column_size_var_name("user"), "--vrcx-0-col-user");
    assert_eq!(column_size_var_name("a-b_c"), "--vrcx-0-col-a-b_c");
    // A dot or a bracket is not a word character.
    assert_eq!(column_size_var_name("a.b[c]"), "--vrcx-0-col-a_b_c_");
    assert_eq!(column_size_var_name(""), "--vrcx-0-col-");
    assert_eq!(column_size_var("user"), "var(--vrcx-0-col-user)");
}

#[test]
fn size_vars_and_sums_follow_the_columns() {
    let columns = vec![column("a", 100.0), column("b", 42.0)];
    assert_eq!(
        column_size_vars(&columns),
        vec![
            ("--vrcx-0-col-a".to_owned(), "100px".to_owned()),
            ("--vrcx-0-col-b".to_owned(), "42px".to_owned()),
        ]
    );
    assert_eq!(
        column_size_sum(&columns),
        "calc(var(--vrcx-0-col-a) + var(--vrcx-0-col-b))"
    );
    assert_eq!(column_size_sum(&[]), "0px");
    // A fractional size keeps its decimal.
    let fractional = vec![column("c", 12.5)];
    assert_eq!(column_size_vars(&fractional)[0].1, "12.5px");
}

#[test]
fn grid_layout_stretches_the_chosen_column() {
    let columns = vec![column("a", 100.0), column("b", 42.0)];
    let (template, min_width) = column_grid_layout(&columns, Some("b"));
    assert_eq!(
        template,
        "var(--vrcx-0-col-a) minmax(var(--vrcx-0-col-b), 1fr)"
    );
    assert_eq!(min_width, column_size_sum(&columns));
    // No stretch column means plain tracks.
    assert_eq!(
        column_grid_layout(&columns, None).0,
        "var(--vrcx-0-col-a) var(--vrcx-0-col-b)"
    );
    // An unknown stretch id is ignored.
    assert_eq!(
        column_grid_layout(&columns, Some("z")).0,
        "var(--vrcx-0-col-a) var(--vrcx-0-col-b)"
    );
    assert_eq!(column_grid_layout(&[], None), (String::new(), "0px".to_owned()));
}

#[test]
fn minute_steps_floor_and_clamp() {
    assert_eq!(normalize_minute_step(15.0), 15);
    assert_eq!(normalize_minute_step(15.9), 15);
    assert_eq!(normalize_minute_step(0.5), 1);
    assert_eq!(normalize_minute_step(0.0), 1);
    assert_eq!(normalize_minute_step(-5.0), 1);
    assert_eq!(normalize_minute_step(60.0), 60);
    assert_eq!(normalize_minute_step(61.0), 1);
    assert_eq!(normalize_minute_step(f64::NAN), 1);
    assert_eq!(normalize_minute_step(f64::INFINITY), 1);
}

#[test]
fn minute_options_step_to_sixty() {
    assert_eq!(minute_options(15.0).len(), 4);
    assert_eq!(minute_options(15.0)[0], "00");
    assert_eq!(minute_options(15.0)[1], "15");
    assert_eq!(minute_options(15.0)[3], "45");
    // A step of 1 lists every minute.
    assert_eq!(minute_options(1.0).len(), 60);
    assert_eq!(minute_options(1.0)[9], "09");
    // An out-of-range step falls back to 1.
    assert_eq!(minute_options(0.0).len(), 60);
    // A step that does not divide 60 stops before it.
    assert_eq!(minute_options(7.0).len(), 9);
    assert_eq!(minute_options(7.0).last().map(String::as_str), Some("56"));
}

#[test]
fn snapping_rounds_down_to_the_slot() {
    assert_eq!(snap_minute_down("10:37", 15.0), "10:30");
    assert_eq!(snap_minute_down("10:00", 15.0), "10:00");
    assert_eq!(snap_minute_down("10:59", 15.0), "10:45");
    // Missing parts default to zero.
    assert_eq!(snap_minute_down("", 15.0), "00:00");
    assert_eq!(snap_minute_down("10", 15.0), "10:00");
    // Garbage minutes read as zero.
    assert_eq!(snap_minute_down("10:xx", 15.0), "10:00");
}

#[test]
fn slot_ends_cover_the_step_and_stop_at_59() {
    assert_eq!(slot_end_time("10:37", 15.0), "10:44");
    assert_eq!(slot_end_time("10:00", 15.0), "10:14");
    assert_eq!(slot_end_time("10:45", 15.0), "10:59");
    // A one minute step ends in the same minute.
    assert_eq!(slot_end_time("10:05", 1.0), "10:05");
}

#[test]
fn time_values_and_stripping() {
    let date = DateTime {
        year: 2024,
        month: 3,
        day: 5,
        hour: 7,
        minute: 8,
        second: 9,
        millisecond: 123,
    };
    assert_eq!(time_value(Some(date), "00:00"), "07:08");
    assert_eq!(time_value(None, "12:34"), "12:34");
    let stripped = strip_time(date);
    assert_eq!(stripped.hour, 0);
    assert_eq!(stripped.second, 0);
    assert_eq!(stripped.millisecond, 0);
    assert_eq!(stripped.day, 5);
}

#[test]
fn combining_a_date_and_a_time() {
    let date = DateTime {
        year: 2024,
        month: 3,
        day: 5,
        hour: 0,
        minute: 0,
        second: 0,
        millisecond: 0,
    };
    let start = combine_date_time(date, "09:30", false);
    assert_eq!((start.hour, start.minute, start.second, start.millisecond), (9, 30, 0, 0));
    let end = combine_date_time(date, "09:30", true);
    assert_eq!((end.hour, end.minute, end.second, end.millisecond), (9, 30, 59, 999));
    // Missing parts are zero.
    let broken = combine_date_time(date, "", true);
    assert_eq!((broken.hour, broken.minute), (0, 0));
    assert_eq!(broken.second, 59);
}

#[test]
fn a_range_needs_a_start_date() {
    let from = DateTime {
        year: 2024,
        month: 3,
        day: 5,
        hour: 0,
        minute: 0,
        second: 0,
        millisecond: 0,
    };
    let to = DateTime { day: 6, ..from };
    let (start, end) = date_time_range(Some(from), Some(to), "09:00", "17:00");
    let start = start.expect("start");
    let end = end.expect("end");
    assert_eq!((start.day, start.hour, start.second), (5, 9, 0));
    assert_eq!((end.day, end.hour, end.second, end.millisecond), (6, 17, 59, 999));

    // Without an end date the start date is used.
    let (_, end) = date_time_range(Some(from), None, "09:00", "17:00");
    assert_eq!(end.expect("end").day, 5);

    // Without a start date both ends are absent.
    assert_eq!(date_time_range(None, None, "09:00", "17:00"), (None, None));
    assert_eq!(date_time_range(None, Some(to), "09:00", "17:00"), (None, None));
}

#[test]
fn dates_round_trip_through_millis() {
    let millis = 1_709_622_489_123i64;
    let date = DateTime::from_millis(millis).expect("date");
    assert_eq!(date.year, 2024);
    assert_eq!(date.month, 3);
    assert_eq!(date.day, 5);
    assert_eq!(date.hour, 7);
    assert_eq!(date.millisecond, 123);
    assert_eq!(date.to_millis(), Some(millis));
    // Absurd millis do not panic.
    assert!(DateTime::from_millis(i64::MAX).is_none());
    // An invalid civil date cannot be converted.
    let broken = DateTime { year: 2024, month: 2, day: 31, hour: 0, minute: 0, second: 0, millisecond: 0 };
    assert!(broken.to_millis().is_none());
}
