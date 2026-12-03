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
fn config_keys_are_the_web_strings() {
    assert_eq!(config_key("range"), Some("VRCX_ActivityPageRange"));
    assert_eq!(
        config_key("showHomeWorld"),
        Some("VRCX_ActivityPageShowHomeWorld")
    );
    assert_eq!(
        config_key("companionOrder"),
        Some("VRCX_ActivityPageCompanionOrder")
    );
    assert_eq!(config_key("nope"), None);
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

#[test]
fn period_directions_and_averages() {
    assert_eq!(period_direction(10, 10), Direction::Same);
    assert_eq!(period_direction(11, 10), Direction::More);
    assert_eq!(period_direction(9, 10), Direction::Less);
    assert_eq!(average_minutes_per_day(100, 30), 3);
    // Half rounds up, as `Math.round` does.
    assert_eq!(average_minutes_per_day(5, 2), 3);
    assert_eq!(average_minutes_per_day(1, 3), 0);
    assert_eq!(average_minutes_per_day(100, 0), 0);
    assert_eq!(average_minutes_per_day(-5, 2), -3);
}

#[test]
fn access_shares_and_visibility() {
    assert_eq!(access_share(1, 2), 50);
    assert_eq!(access_share(1, 3), 33);
    assert_eq!(access_share(2, 3), 67);
    assert_eq!(access_share(1, 0), 0);
    assert_eq!(access_share(0, 10), 0);

    let slices = vec![
        AccessSlice { access: "public".into(), minutes: 990 },
        AccessSlice { access: "friends".into(), minutes: 9 },
        AccessSlice { access: "group".into(), minutes: 1 },
    ];
    let visible = visible_access_slices(&slices);
    // 9/1000 is 1%, which passes; 1/1000 rounds to 0%, which does not.
    assert_eq!(
        visible.iter().map(|s| s.access.as_str()).collect::<Vec<_>>(),
        vec!["public", "friends"]
    );
    assert!(visible_access_slices(&[]).is_empty());
    // Without a total nothing is visible.
    let zero = vec![AccessSlice { access: "public".into(), minutes: 0 }];
    assert!(visible_access_slices(&zero).is_empty());
}

#[test]
fn heatmap_buckets_become_percentiles() {
    assert_eq!(normalize_heatmap_buckets(&[]), Vec::<f64>::new());
    assert_eq!(normalize_heatmap_buckets(&[0, 0]), vec![0.0, 0.0]);
    let normalized = normalize_heatmap_buckets(&[1, 2, 3]);
    assert_eq!(normalized, vec![1.0 / 3.0, 2.0 / 3.0, 1.0]);
    // Zero stays zero, and duplicates share a rank.
    let with_zero = normalize_heatmap_buckets(&[0, 5, 5]);
    assert_eq!(with_zero[0], 0.0);
    assert_eq!(with_zero[1], 1.0);
    assert_eq!(with_zero[2], 1.0);
    // Input order is preserved.
    let out_of_order = normalize_heatmap_buckets(&[3, 1, 2]);
    assert_eq!(out_of_order, vec![1.0, 1.0 / 3.0, 2.0 / 3.0]);
}

#[test]
fn hour_totals_need_a_full_week() {
    let mut raw = vec![0i64; 7 * HOURS_PER_DAY];
    // Hour 2 on every day gets 1; hour 5 gets 2 on one day.
    for day in 0..7 {
        raw[day * HOURS_PER_DAY + 2] = 1;
    }
    raw[3 * HOURS_PER_DAY + 5] = 2;
    let totals = hour_totals(&raw);
    assert_eq!(totals[2], 7);
    assert_eq!(totals[5], 2);
    assert_eq!(totals[0], 0);
    // A short array has no totals at all.
    assert_eq!(hour_totals(&[1, 2, 3]), vec![0; HOURS_PER_DAY]);
}

#[test]
fn the_peak_hour_is_the_busiest_one() {
    let mut raw = vec![0i64; 7 * HOURS_PER_DAY];
    for day in 0..7 {
        raw[day * HOURS_PER_DAY + 20] = 1;
    }
    raw[9] = 1;
    assert_eq!(peak_hour(&raw), Some(20));
    // Ties go to the earlier hour.
    assert_eq!(peak_hour(&vec![1i64; 7 * HOURS_PER_DAY]), Some(0));
    // Nothing positive has no peak.
    assert_eq!(peak_hour(&vec![0i64; 7 * HOURS_PER_DAY]), None);
    assert_eq!(peak_hour(&[]), None);
}

#[test]
fn the_late_night_share_is_a_percentage() {
    let mut raw = vec![0i64; 7 * HOURS_PER_DAY];
    raw[0] = 1; // midnight
    raw[6] = 3; // 06:00, not late
    assert_eq!(late_night_share(&raw), 25);
    // All late night.
    assert_eq!(late_night_share(&vec![1i64; 7 * HOURS_PER_DAY]), 25);
    // Nothing at all.
    assert_eq!(late_night_share(&vec![0i64; 7 * HOURS_PER_DAY]), 0);
    assert_eq!(late_night_share(&[]), 0);
}

#[test]
fn activity_detection_needs_minutes() {
    assert!(has_any_activity(Some(&view()), Some(1)));
    assert!(!has_any_activity(Some(&view()), Some(0)));
    assert!(!has_any_activity(Some(&view()), None));
    assert!(!has_any_activity(None, Some(100)));
    assert_eq!(
        access_bucket_label_key("groupPlus"),
        "view.activity.access.groupPlus"
    );
}
