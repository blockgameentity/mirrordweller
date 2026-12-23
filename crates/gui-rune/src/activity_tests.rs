//! Tests moved out of `activity.rs` so both files stay inside the
//! 400-line cap.

use super::*;

use serde_json::json;

fn view() -> View {
    View {
        range_days: 30,
        window_from_ms: 0,
        window_to_ms: 0,
        utc_offset_minutes: 0,
        first_source_at: None,
    }
}

#[test]
fn companion_order_normalises() {
    assert_eq!(normalize_companion_order(Some("days")), CompanionOrder::Days);
    assert_eq!(
        normalize_companion_order(Some("minutes")),
        CompanionOrder::Minutes
    );
    assert_eq!(normalize_companion_order(Some("hours")), DEFAULT_COMPANION_ORDER);
    assert_eq!(normalize_companion_order(None), DEFAULT_COMPANION_ORDER);
}

#[test]
fn home_world_ids_need_the_prefix() {
    assert_eq!(home_world_id(Some(&json!("wrld_1:123"))), "wrld_1");
    assert_eq!(home_world_id(Some(&json!(" wrld_9 "))), "wrld_9");
    assert_eq!(home_world_id(Some(&json!("usr_1"))), "");
    assert_eq!(home_world_id(Some(&json!(""))), "");
    assert_eq!(home_world_id(Some(&json!(42))), "");
    assert_eq!(home_world_id(None), "");
}

#[test]
fn ranges_normalise_and_report_their_days() {
    for range in RANGES {
        assert_eq!(normalize_range(Some(range)), *range);
    }
    assert_eq!(normalize_range(Some("7")), DEFAULT_RANGE);
    assert_eq!(normalize_range(None), DEFAULT_RANGE);
    assert_eq!(range_days("all"), 0);
    assert_eq!(range_days("30"), 30);
    assert_eq!(range_days("365"), 365);
}

#[test]
fn local_day_ends_respect_the_offset() {
    // 2024-03-05T12:00Z, UTC: the day ends at midnight on the 6th.
    let noon = 1_709_640_000_000;
    assert_eq!(local_day_end_ms(noon, 0), 1_709_683_200_000);
    // At +540 (JST) the local day already ended 15 hours ago.
    assert_eq!(local_day_end_ms(noon, 540), 1_709_683_200_000 - 9 * 3_600_000);
    // Exactly at midnight, the *same* day's end is returned.
    assert_eq!(local_day_end_ms(1_709_596_800_000, 0), 1_709_683_200_000);
    // A negative timestamp floors instead of truncating toward zero.
    assert_eq!(local_day_end_ms(-1, 0), 0);
}

#[test]
fn window_end_and_paging_predicates() {
    let now = 1_709_640_000_000;
    let ends = View {
        window_to_ms: local_day_end_ms(now, 0),
        ..view()
    };
    assert!(window_ends_now(&ends, now));
    let not_ends = View {
        window_to_ms: local_day_end_ms(now, 0) - 1,
        ..view()
    };
    assert!(!window_ends_now(&not_ends, now));

    // No coverage means no paging back.
    assert!(!can_page_back(&view()));
    let with_coverage = View {
        window_from_ms: 1_000,
        first_source_at: Some("1970-01-01T00:00:00Z".into()),
        ..view()
    };
    assert!(can_page_back(&with_coverage));
    // Data newer than the window start cannot page back.
    let newer = View {
        window_from_ms: 0,
        first_source_at: Some("2024-01-01T00:00:00Z".into()),
        ..view()
    };
    assert!(!can_page_back(&newer));
    // An unbounded range never pages.
    let unbounded = View {
        range_days: 0,
        window_from_ms: 1_000,
        first_source_at: Some("1970-01-01T00:00:00Z".into()),
        ..view()
    };
    assert!(!can_page_back(&unbounded));
    // Unparseable coverage is ignored.
    let junk = View {
        window_from_ms: 1_000,
        first_source_at: Some("nope".into()),
        ..view()
    };
    assert!(!can_page_back(&junk));
}

#[test]
fn previous_and_next_windows_step_by_the_range() {
    let now = 1_709_640_000_000;
    let current = View {
        range_days: 30,
        window_from_ms: 1_000,
        window_to_ms: 2_000,
        ..view()
    };
    let previous = previous_window(&current, None);
    assert_eq!(previous.window_to_ms, 1_000);
    assert_eq!(previous.range_days, 30);
    assert!(!previous.custom);
    // A custom override stays custom.
    let custom = WindowOverride {
        range_days: 5,
        window_to_ms: 9,
        custom: true,
    };
    assert!(previous_window(&current, Some(custom)).custom);

    // Stepping forward from an old window lands 30 days later.
    let stepped = next_window(&current, None, now).expect("next");
    assert_eq!(stepped.window_to_ms, 2_000 + 30 * DAY_MS);
    assert!(!stepped.custom);

    // A window that already ends at the current day cannot step forward.
    let at_end = View {
        range_days: 30,
        window_to_ms: local_day_end_ms(now, 0),
        ..view()
    };
    assert!(next_window(&at_end, None, now).is_none());
    // ...unless it is custom, which clamps instead.
    let clamped = next_window(&at_end, Some(custom), now).expect("custom");
    assert_eq!(clamped.window_to_ms, local_day_end_ms(now, 0));
    assert!(clamped.custom);
}

#[test]
fn custom_windows_span_both_days_inclusively() {
    let from = Date { year: 2024, month0: 2, day: 1 };
    let to = Date { year: 2024, month0: 2, day: 5 };
    let window = custom_window(from, to, 0);
    assert_eq!(window.range_days, 5);
    assert!(window.custom);
    assert_eq!(window.window_to_ms, 1_709_683_200_000);
    // The order of the two dates does not matter.
    let reversed = custom_window(to, from, 0);
    assert_eq!(reversed.range_days, 5);
    // A single day is one day long.
    assert_eq!(custom_window(from, from, 0).range_days, 1);
    // The offset shifts the end.
    assert_eq!(
        custom_window(from, to, 540).window_to_ms,
        1_709_683_200_000 - 540 * MINUTE_MS
    );
}

#[test]
fn local_dates_parse_with_the_web_clamping() {
    assert_eq!(
        parse_local_date("2024-03-05"),
        Date { year: 2024, month0: 2, day: 5 }
    );
    // Missing pieces read as zero, with the month clamped to January and the
    // day to the 1st.
    assert_eq!(parse_local_date("2024"), Date { year: 2024, month0: 0, day: 1 });
    assert_eq!(parse_local_date(""), Date { year: 0, month0: 0, day: 1 });
    assert_eq!(parse_local_date("x-y-z"), Date { year: 0, month0: 0, day: 1 });
    // A month of 00 clamps to 0 rather than going negative.
    assert_eq!(parse_local_date("2024-00-10"), Date { year: 2024, month0: 0, day: 10 });
}

#[test]
fn date_keys_and_window_ranges_are_local_days() {
    assert_eq!(date_key_at(1_709_640_000_000, 0), "2024-03-05");
    // The offset pushes the same instant to the next local day.
    assert_eq!(date_key_at(1_709_640_000_000, 600), "2024-03-05");
    assert_eq!(date_key_at(1_709_683_199_000, 0), "2024-03-05");
    assert_eq!(date_key_at(1_709_683_200_000, 0), "2024-03-06");

    let window = WindowOverride {
        range_days: 2,
        window_to_ms: 1_709_683_200_000,
        custom: false,
    };
    assert_eq!(
        window_date_range(window, 0),
        ("2024-03-04".to_owned(), "2024-03-05".to_owned())
    );
}

