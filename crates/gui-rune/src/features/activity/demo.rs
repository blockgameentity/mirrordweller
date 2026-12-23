//! Made-up numbers, so an offline snapshot shows the page in use.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Days, Local};
use vrcx_0_contracts::activity_page::{
    ActivityJourneyCompanion, ActivityJourneyVisit, ActivityPageAccessSlice,
    ActivityPageCompanionRow, ActivityPageFadingRow, ActivityPagePreviousSummary,
    ActivityPageView, ActivityPageWorldRow, ActivitySeriesPoint,
};
use vrcx_0_contracts::AvatarUsageRow;

use super::journey_load::{Photos, Shot};
use super::journey_model;
use super::model::{day_bounds, Mode};
use super::{Mutual, World};
use crate::state::State;

const WORLDS: [(&str, &str); 6] = [
    ("wrld_demo-pug", "The Great Pug"),
    ("wrld_demo-roof", "Midnight Rooftop"),
    ("wrld_demo-library", "Quiet Library"),
    ("wrld_demo-station", "Orbital Station with a very long name"),
    ("wrld_demo-lake", "Lake House"),
    ("wrld_demo-club", "Night Club"),
];

fn friend(index: usize) -> (String, &'static str) {
    let names = ["Miru", "Kestrel", "Oda", "Nim", "Tavi"];
    (format!("usr_00000000-0000-4000-8000-{index:012}"), names[index % names.len()])
}

fn person(index: usize, name: &str, days: i64, minutes: i64) -> ActivityPageCompanionRow {
    ActivityPageCompanionRow {
        user_id: friend(index).0,
        display_name: name.to_owned(),
        minutes,
        co_days: days,
        ..ActivityPageCompanionRow::default()
    }
}

fn view() -> ActivityPageView {
    let today = Local::now().date_naive();
    let mut view = ActivityPageView { range_days: 30, ..ActivityPageView::default() };
    view.summary.total_minutes = 4_710;
    view.summary.window_days = 30;
    view.summary.active_days = 22;
    view.summary.session_count = 41;
    view.summary.longest_session_minutes = 402;
    view.previous =
        ActivityPagePreviousSummary { total_minutes: 3_900, active_days: 19, has_data: true };
    view.series.points = (0..30_u64)
        .map(|i| {
            let day = today.checked_sub_days(Days::new(29 - i)).unwrap_or(today);
            let key = day.format("%Y-%m-%d").to_string();
            let minutes = [0, 95, 210, 40, 320, 160, 0, 75, 400, 130][(i % 10) as usize];
            ActivitySeriesPoint { start_date: key.clone(), end_date: key, minutes }
        })
        .collect();
    view.access_split = [("public", 2100), ("friends", 1500), ("invite", 700), ("group", 410)]
        .map(|(access, minutes)| ActivityPageAccessSlice { access: access.to_owned(), minutes })
        .to_vec();
    view.worlds.distinct_count = 63;
    view.worlds.top = WORLDS
        .iter()
        .enumerate()
        .map(|(i, (id, name))| ActivityPageWorldRow {
            world_id: (*id).to_owned(),
            world_name: (*name).to_owned(),
            minutes: 900 - 130 * i as i64,
            visit_count: 24 - 3 * i as i64,
            ..ActivityPageWorldRow::default()
        })
        .collect();
    view.people.encountered_count = 312;
    view.people.companions =
        (0..5).map(|i| person(i, friend(i).1, 18 - 3 * i as i64, 1400 - 230 * i as i64)).collect();
    view.people.strangers = vec![
        person(20, "Pocket Comet", 7, 380),
        person(21, "hex_owl", 5, 190),
        person(22, "A stranger with a long display name", 3, 95),
    ];
    view.people.fading = vec![ActivityPageFadingRow {
        user_id: friend(3).0,
        display_name: "Nim".to_owned(),
        drop_percent: 70,
        last_seen_together: "2026-11-02T20:00:00Z".to_owned(),
        ..ActivityPageFadingRow::default()
    }];
    view.coverage.first_source_at = "2025-03-14T00:00:00Z".to_owned();
    view
}

fn visits() -> (Vec<String>, Vec<ActivityJourneyVisit>) {
    let today = Local::now().date_naive();
    let mut days = Vec::new();
    let mut visits = Vec::new();
    for back in 0..3_u64 {
        let day = today.checked_sub_days(Days::new(back)).unwrap_or(today);
        let key = day.format("%Y-%m-%d").to_string();
        let start = day_bounds(&key).map_or(0, |b| b.0);
        days.push(key);
        for (slot, (hour, minutes)) in [(23, 45), (21, 110), (20, 3)].into_iter().enumerate() {
            let (world, name) = WORLDS[(back as usize + slot) % WORLDS.len()];
            let count = [14, 3, 0][slot];
            let companions = (0..count)
                .map(|i| ActivityJourneyCompanion {
                    user_id: friend(if i < 3 { i } else { 100 + i }).0,
                    display_name: if i < 3 {
                        friend(i).1.to_owned()
                    } else {
                        format!("Visitor {i}")
                    },
                    is_friend: i < if slot == 0 { 3 } else { 1 },
                    shared_ms: (minutes as i64 - i as i64 * 2).max(1) * 60_000,
                })
                .collect();
            let start_ms = start + hour * 3_600_000;
            visits.push(ActivityJourneyVisit {
                location: format!("{world}:{slot}123~friends(usr_demo)~region(eu)"),
                world_id: world.to_owned(),
                world_name: name.to_owned(),
                start_ms,
                end_ms: start_ms + minutes as i64 * 60_000,
                companions,
                ..ActivityJourneyVisit::default()
            });
        }
    }
    (days, visits)
}

/// Two screenshots under the first visits, drawn here.
fn photos(visits: &[ActivityJourneyVisit]) -> HashMap<String, Photos> {
    let shot = |seed: u32| Shot {
        path: format!("/demo/VRChat_{seed}.png"),
        name: format!("VRChat_2026-12-2{seed}.png"),
        image: Some(Arc::new(crate::features::media::picture(seed, 400, 225))),
        full: None,
    };
    visits
        .iter()
        .step_by(3)
        .enumerate()
        .map(|(i, visit)| {
            let seed = i as u32 * 2;
            let shots = vec![shot(seed), shot(seed + 1)];
            (journey_model::visit_key(visit), Photos { total: 9, shots })
        })
        .collect()
}

/// The journey instead of the overview.
pub fn demo_journey(s: &mut State) {
    s.features.activity.prefs.mode = Mode::Journey;
}

pub fn demo(s: &mut State) {
    let me = s.store.me().to_owned();
    let slice = &mut s.features.activity;
    slice.owner = me;
    slice.prefs.loaded = true;
    slice.prefs.frames = true;
    slice.prefs.nameplates = true;
    slice.view = Some(Arc::new(view()));
    slice.heatmap = (0..168)
        .map(|slot| {
            let (day, hour) = (slot / 24, slot % 24);
            let evening: [f64; 24] = [
                40., 20., 8., 0., 0., 0., 0., 0., 0., 0., 5., 10., 20., 15., 25., 30., 45., 60.,
                90., 130., 170., 190., 140., 80.,
            ];
            evening[hour] * if day == 0 || day == 6 { 1.6 } else { 1.0 }
        })
        .collect();
    for (id, name) in WORLDS {
        let world =
            World { name: name.to_owned(), author: "Someone".to_owned(), ..World::default() };
        slice.worlds.insert(id.to_owned(), world);
    }
    let shared = ["Miru", "Oda", "Tavi"]
        .map(|name| Mutual { name: name.to_owned(), image_url: String::new() });
    slice.mutuals.insert(friend(20).0, shared.to_vec());
    slice.avatars = ["Paper Fox", "Moth", ""]
        .iter()
        .enumerate()
        .map(|(i, name)| AvatarUsageRow {
            avatar_id: format!("avtr_demo-{i}"),
            name: (*name).to_owned(),
            thumbnail_image_url: String::new(),
            image_url: String::new(),
            time_spent: (90 - 30 * i as i64) * 3_600_000,
        })
        .collect();
    let (days, visits) = visits();
    slice.journey.listed = days.clone();
    slice.journey.days = days;
    slice.journey.loaded = slice.journey.listed.len();
    slice.journey.photos = photos(&visits);
    slice.journey.visits = Arc::new(visits);
}
