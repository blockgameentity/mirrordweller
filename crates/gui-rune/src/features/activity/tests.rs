use chrono::NaiveDate;
use rune::{Env, Runtime};
use vrcx_0_contracts::activity_page::{ActivityJourneyCompanion, ActivityJourneyVisit};

use super::model::{day_bounds, local_day, Density, Mode};
use super::{journey_model, range, stats, time};
use crate::state::{Route, State};

fn day(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

fn days(list: &[&str]) -> Vec<String> {
    list.iter().map(|d| (*d).to_owned()).collect()
}

fn person(id: &str, friend: bool) -> ActivityJourneyCompanion {
    ActivityJourneyCompanion {
        user_id: id.to_owned(),
        display_name: id.to_owned(),
        is_friend: friend,
        shared_ms: 1,
    }
}

fn visit(start_ms: i64, minutes: i64, people: Vec<ActivityJourneyCompanion>) -> ActivityJourneyVisit {
    ActivityJourneyVisit {
        location: "wrld_a:1".to_owned(),
        world_id: "wrld_a".to_owned(),
        start_ms,
        end_ms: start_ms + minutes * 60_000,
        companions: people,
        ..ActivityJourneyVisit::default()
    }
}

#[test]
fn heat_sums_hours_across_the_week() {
    let mut buckets = vec![0.0; 168];
    buckets[2] = 30.0;
    buckets[24 + 2] = 30.0;
    buckets[20] = 60.0;
    assert_eq!(stats::peak_hour(&buckets), Some(2), "earliest of equals");
    assert_eq!(stats::late_night_percent(&buckets), 50);
    assert_eq!(stats::peak_hour(&[0.0; 168]), None);
    assert_eq!(stats::normalized(&[0.0, 10.0, 500.0]), vec![0.0, 0.5, 1.0]);
}

#[test]
fn chart_top_is_a_round_number_of_hours() {
    assert_eq!(time::ceiling(0), 60);
    assert_eq!(time::ceiling(400), 480);
    assert_eq!(time::ceiling(61), 120);
}

#[test]
fn journey_pages_whole_days_inside_the_range() {
    let all = days(&[
        "2026-03-01", "2026-03-09", "2026-03-02", "2026-03-03", "2026-03-04", "2026-03-05",
        "2026-03-06", "2026-03-07", "2026-03-08",
    ]);
    let listed = journey_model::days_in_range(&all, Some((day("2026-03-02"), day("2026-03-09"))));
    assert_eq!(listed.len(), 8);
    assert_eq!(listed[0], "2026-03-09");
    let (from, to) = journey_model::page_window(&listed, 0, None).unwrap();
    assert_eq!(local_day(from), "2026-03-03", "seven days, newest first");
    assert_eq!(to, day_bounds("2026-03-09").unwrap().1);
    assert!(journey_model::page_window(&listed, 8, None).is_none());
}

#[test]
fn a_short_visit_with_nobody_close_is_brief() {
    let short = visit(0, 3, vec![person("x", false)]);
    let view = journey_model::view(&short, |_| false, 0, "", Density::Standard);
    assert!(view.brief);
    assert!(!journey_model::view(&short, |_| false, 1, "", Density::Standard).brief, "has a photo");
    assert!(!journey_model::view(&short, |id| id == "x", 0, "", Density::Standard).brief);
    let home = visit(0, 90, Vec::new());
    assert!(journey_model::view(&home, |_| false, 0, "wrld_a", Density::Standard).brief);
}

#[test]
fn strangers_are_named_only_in_small_instances() {
    let people = |n: usize| (0..n).map(|i| person(&format!("p{i}"), i == 0)).collect();
    let small = visit(0, 60, people(8));
    let view = journey_model::view(&small, |_| false, 0, "", Density::Dense);
    assert_eq!((view.close.len(), view.strangers.len(), view.others.len()), (1, 2, 5));
    let big = visit(0, 60, people(20));
    let view = journey_model::view(&big, |_| false, 0, "", Density::Standard);
    assert_eq!((view.close.len(), view.strangers.len(), view.others.len()), (1, 0, 19));
}

#[test]
fn a_reloaded_visit_replaces_the_old_one() {
    let mut visits = vec![visit(10, 1, Vec::new())];
    journey_model::merge(&mut visits, vec![visit(10, 5, Vec::new()), visit(20, 1, Vec::new())]);
    assert_eq!(visits.len(), 2);
    assert_eq!(visits[0].start_ms, 20);
    assert_eq!(visits[1].end_ms, 10 + 5 * 60_000);
}

#[test]
fn a_range_left_open_is_closed() {
    use crate::ui::date_range::{Options, Picker};
    let chosen = |from: &str, to: &str| {
        let range = Picker::for_days(from, to, Options::default()).range(Options::default());
        range::closed(range.unwrap(), day("2026-03-15"))
    };
    assert_eq!(chosen("2026-03-04", "2026-03-10"), Some((day("2026-03-04"), day("2026-03-10"))));
    assert_eq!(chosen("2026-03-04", ""), Some((day("2026-03-04"), day("2026-03-15"))));
    assert_eq!(chosen("", "2026-03-10"), Some((day("2026-03-10"), day("2026-03-10"))));
    assert_eq!(chosen("", ""), None);
}

#[test]
fn the_page_draws_full_and_empty_in_both_modes() {
    for size in [(1280.0, 800.0), (880.0, 560.0)] {
        for mode in [Mode::Overview, Mode::Journey] {
            for filled in [true, false] {
                let mut s = State::default();
                crate::demo::fill(&mut s);
                if !filled {
                    s.features.activity = super::Slice::default();
                }
                s.route = Route::Activity;
                s.features.activity.prefs.mode = mode;
                for open in ["activity-heatmap", "activity-fading", "activity-world-ranking"] {
                    s.features.activity.expanded.insert(open);
                }
                let mut window = Runtime::new(s, crate::view, size, Env::new(true, 1.0));
                window.frame(0.0);
                window.frame(1.0);
                assert!(window.find("activity-bar").is_some(), "{mode:?} {filled} at {size:?}");
            }
        }
    }
}

#[test]
fn a_group_instance_is_named_by_its_group() {
    let mut s = crate::state::State::default();
    let location = "wrld_a:1~group(grp_a)~groupAccessType(plus)~region(eu)";
    let before = super::journey_row::access(&s, location);
    let group = crate::features::now::groups::Group {
        name: "Night Owls".to_owned(),
        ..Default::default()
    };
    s.features.now.info.groups.insert("grp_a".to_owned(), Some(group));
    let after = super::journey_row::access(&s, location);
    assert!(!before.contains("Night Owls"));
    assert!(after.ends_with("(Night Owls)"), "{after}");
}

#[test]
fn journey_cosmetics_are_asked_for_only_when_switched_on() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    s.features.now.decorations.templates.clear();
    crate::features::now::decorations::want_for(&mut s, false, false);
    assert!(s.features.now.decorations.templates.is_empty());
    crate::features::now::decorations::want_for(&mut s, true, false);
    let asked: Vec<&String> = s.features.now.decorations.templates.keys().collect();
    assert_eq!(asked, ["demo-frame"]);
}

#[test]
fn time_is_told_in_hours_and_minutes_and_a_lot_of_it_in_hours() {
    let told = [0, 3, 18, 113, 240, 606, 2529].map(super::model::spent);
    assert_eq!(told, ["0h", "3m", "18m", "1h 53m", "4h", "10h", "42h"]);
}
