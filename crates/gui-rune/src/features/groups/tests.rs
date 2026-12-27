//! Tests of the groups pages.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use chrono::{DateTime, Local, NaiveDate};
use rune::{Env, Runtime};
use serde_json::{Value, json};

use super::calendar::{self, load, model, month, timeline};
use super::mine::{self, GroupRow, Sort};
use crate::i18n::counted;
use super::moderate::{self, Tab, actions::Bulk, import, logs, record};
use crate::state::{Route, State};
use crate::ui::table_layout::Layout;
use crate::ui::table_layout::kit::{self, Persisted};

fn demo() -> State {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    s
}

fn when(text: &str) -> DateTime<Local> {
    DateTime::parse_from_rfc3339(text).map(|at| at.with_timezone(&Local)).unwrap_or_default()
}

#[test]
fn a_group_row_reads_both_shapes_and_skips_what_is_not_a_group() {
    let row = GroupRow::of(&json!({
        "id": "gmem_1",
        "group": { "id": "grp_1", "name": "Dancers", "ownerId": "usr_me" },
        "myMember": { "visibility": "hidden", "isRepresenting": true },
    }));
    let row = row.unwrap_or_default();
    assert_eq!((row.id.as_str(), row.name.as_str()), ("grp_1", "Dancers"));
    assert_eq!(row.visibility, "hidden");
    assert!(row.representing && row.owned_by("usr_me"));
    assert_eq!(GroupRow::of(&json!({ "id": "gmem_1" })), None);
}

#[test]
fn my_groups_sort_by_name_size_and_game_order() {
    let mut s = demo();
    let list = &mut s.features.groups.mine;
    list.sort = Some(Sort::Members);
    let sizes: Vec<_> = list.visible().iter().filter_map(|group| group.member_count).collect();
    assert!(sizes.is_sorted());
    list.sort = Some(Sort::InGame);
    list.order = vec![list.groups[3].id.clone()];
    assert_eq!(list.visible()[0].id, list.groups[3].id);
    list.order_unavailable = Some("no game".to_owned());
    assert_eq!(list.sort(), Sort::Alphabetical);
    list.search = rune::TextEdit::new("photo".to_owned());
    assert_eq!(list.visible().len(), 1);
}

#[test]
fn leaving_asks_and_never_includes_a_group_you_own() {
    let mut s = demo();
    let owned = s.features.groups.mine.groups[0].clone();
    mine::actions::leave(&mut s, vec![owned]);
    assert!(s.ui.confirm.is_none());
    let other = s.features.groups.mine.groups[1].clone();
    mine::actions::leave(&mut s, vec![other]);
    assert!(s.ui.confirm.is_some());
}

#[test]
fn events_have_a_status_and_a_cancelled_mark() {
    let event = json!({ "startsAt": "2026-12-22T18:00:00Z", "endsAt": "2026-12-22T20:00:00Z" });
    let at = |text| model::status(&event, when(text));
    assert_eq!(at("2026-12-22T17:00:00Z"), Some(model::Status::Upcoming));
    assert_eq!(at("2026-12-22T19:00:00Z"), Some(model::Status::Live));
    assert_eq!(at("2026-12-22T20:00:00Z"), Some(model::Status::Ended));
    for (title, cancelled) in
        [("[Cancelled] quiz", true), ("canceled: quiz", true), ("Cancellation policy", false)]
    {
        assert_eq!(model::cancelled(&json!({ "title": title })), cancelled, "{title}");
    }
}

#[test]
fn a_repeating_title_is_one_series() {
    let event = |day: u32| {
        json!({ "ownerId": "grp_1", "title": "Floor", "startsAt": format!("2026-12-{day:02}T12:00:00Z") })
    };
    let events = [event(4), event(11)];
    let rows: Vec<&Value> = events.iter().collect();
    assert_eq!(model::series(&rows).len(), 1);
    assert!(model::weekly(&rows).is_some());
    assert_eq!(model::current(&rows, when("2026-12-05T00:00:00Z")), 1);
    assert_eq!(model::current(&rows, when("2027-01-01T00:00:00Z")), 1);
}

#[test]
fn the_month_grid_starts_on_the_chosen_weekday() {
    let december = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap_or_default();
    for week_start in [0, 1, 6] {
        let days = month::grid(december, week_start);
        assert_eq!(days.len() % 7, 0);
        assert_eq!(chrono::Datelike::weekday(&days[0]).num_days_from_sunday(), week_start);
        assert!(days.contains(&december));
    }
}

#[test]
fn the_timeline_cuts_events_at_midnight() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap_or_default();
    let local = |day: u32, hour: u32| {
        let naive = NaiveDate::from_ymd_opt(2026, 12, day).and_then(|it| it.and_hms_opt(hour, 0, 0));
        naive.and_then(|it| it.and_local_timezone(Local).earliest()).unwrap_or_default()
    };
    assert_eq!(timeline::span(day, local(21, 22), local(22, 2)), Some((0.0, 2.0)));
    assert_eq!(timeline::span(day, local(22, 23), local(23, 1)), Some((23.0, 24.0)));
    assert_eq!(timeline::span(day, local(21, 22), local(22, 0)), None);
    assert_eq!(timeline::span(day, local(23, 1), local(23, 2)), None);
    // The scrolled line counts hours from the first of the month.
    let month = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap_or_default();
    assert_eq!(timeline::place(month, local(2, 1), local(3, 2)), Some((25.0, 50.0)));
    assert_eq!(timeline::place(month, local(31, 23), local(31, 23)), Some((743.0, 743.0)));
}

#[test]
fn discovery_asks_only_for_what_applies() {
    let mut discover = calendar::Discover { cursor: "abc".to_owned(), ..Default::default() };
    let first = load::discover_params(&discover, false);
    assert_eq!(first, json!({ "scope": "upcoming", "n": 30, "upcomingSort": "startTime_ascending" }));
    discover.live = true;
    discover.linked_only = true;
    let next = load::discover_params(&discover, true);
    assert_eq!(next, json!({ "scope": "live", "n": 30, "requireLinkedInstance": true, "nextCursor": "abc" }));
}

#[test]
fn tabs_follow_permissions() {
    let profile = json!({
        "myMember": { "permissions": [], "roleIds": ["r1"] },
        "roles": [{ "id": "r1", "permissions": ["group-bans-manage"] }],
    });
    let open: Vec<Tab> = Tab::ALL.into_iter().filter(|tab| moderate::allowed(&profile, *tab)).collect();
    assert_eq!(open, [Tab::Members, Tab::Bans, Tab::Blocked]);
    let owner = json!({ "myMember": { "permissions": ["*"] } });
    assert!(Tab::ALL.into_iter().all(|tab| moderate::allowed(&owner, tab)));
}

#[test]
fn role_changes_only_name_roles_that_would_change() {
    let mut s = demo();
    s.features.groups.moderate.roles = BTreeSet::from(["grol_host".to_owned()]);
    let targets = moderate::actions::targets(&s, &Bulk::AddRoles);
    assert_eq!(targets.len(), 2);
    for target in &targets {
        let row = &s.features.groups.moderate.table().rows;
        let held = row.iter().find(|it| record::user_id(it) == target["userId"]);
        let has = held.map(record::role_ids).unwrap_or_default().contains(&"grol_host".to_owned());
        assert_eq!(target["roleIds"].as_array().map_or(0, Vec::len), usize::from(!has));
    }
}

#[test]
fn a_bulk_action_asks_first() {
    let mut s = demo();
    moderate::actions::ask_bulk(&mut s, Bulk::Ban);
    assert!(s.ui.confirm.is_some());
    assert_eq!(s.features.groups.moderate.progress, None);
}

#[test]
fn the_log_export_quotes_and_drops_skipped_columns() {
    let row = json!({
        "created_at": "2026-12-22T00:00:00Z",
        "eventType": "group.update",
        "actorDisplayName": "A, \"B\"",
        "data": { "name": "x" },
    });
    let skipped = BTreeSet::from(["description"]);
    assert_eq!(
        logs::csv(&[&row], &skipped),
        "created_at,eventType,actorDisplayName,data\n2026-12-22T00:00:00Z,group.update,\"A, \"\"B\"\"\",\"{\"\"name\"\":\"\"x\"\"}\""
    );
    assert_eq!(logs::type_name("group.member.role_assign"), "Role given");
    assert_eq!(logs::type_name("group.member.role.unassign"), "Role taken away");
    assert_eq!(logs::type_name("group.banner.swap-now"), "Banner swap now");
    let change = json!({ "name": { "old": "a", "new": "b" }, "tag": { "new": "c" } });
    assert_eq!(logs::data_lines(&change), "name: a \u{2192} b\ntag: \u{2014} \u{2192} c");
}

#[test]
fn a_pasted_list_yields_each_user_once() {
    let one = "usr_11111111-1111-1111-1111-111111111111";
    let text = format!("https://vrchat.com/home/user/{one}, {one}\nusr_nope");
    assert_eq!(import::user_ids(&text), [one]);
}

/// Draws `set` at both window sizes and in both themes; true when it does not panic.
fn draws(set: fn(&mut State)) -> bool {
    [crate::SIZE, (880.0, 560.0)].into_iter().all(|size| {
        [true, false].into_iter().all(|dark| {
            catch_unwind(AssertUnwindSafe(|| {
                let mut s = demo();
                s.dark = dark;
                set(&mut s);
                let mut window = Runtime::new(s, crate::view, size, Env::new(dark, 1.0));
                window.frame(0.0);
                window.frame(1.0);
            }))
            .is_ok()
        })
    })
}

type Setup = fn(&mut State);

#[test]
fn every_groups_view_and_dialog_draws() {
    let cases: [(&str, Setup); 14] = [
        ("list", |s| s.route = Route::MyGroups),
        ("edit", |s| {
            s.route = Route::MyGroups;
            mine::view::toggle_edit(s);
            s.features.groups.mine.selected.insert(s.features.groups.mine.groups[1].id.clone());
        }),
        ("row menu", |s| {
            s.route = Route::MyGroups;
            s.ui.open = Some(format!("mygroup-{}", s.features.groups.mine.groups[0].id));
        }),
        ("month", |s| calendar_view(s, calendar::View::Month)),
        ("timeline", |s| calendar_view(s, calendar::View::Timeline)),
        ("events", |s| calendar_view(s, calendar::View::List)),
        ("discover", |s| calendar_view(s, calendar::View::Discover)),
        ("members", |s| desk(s, Tab::Members)),
        ("bans", |s| desk(s, Tab::Bans)),
        ("requests", |s| desk(s, Tab::Requests)),
        ("logs", |s| desk(s, Tab::Logs)),
        ("ban import", |s| {
            desk(s, Tab::Bans);
            s.features.groups.moderate.import = Some(Default::default());
        }),
        ("log export", |s| {
            desk(s, Tab::Logs);
            s.features.groups.moderate.logs.export_open = true;
        }),
        ("reports", |s| {
            s.route = Route::MyGroups;
            s.ui.open = Some(moderate::reports::DIALOG.to_owned());
        }),
    ];
    let bad: Vec<&str> = cases.iter().filter(|(_, set)| !draws(*set)).map(|(name, _)| *name).collect();
    assert!(bad.is_empty(), "these crash: {bad:?}");
}

fn calendar_view(s: &mut State, view: calendar::View) {
    s.route = Route::MyGroups;
    s.features.groups.on_calendar = true;
    s.features.groups.calendar.view = view;
}

fn desk(s: &mut State, tab: Tab) {
    s.route = Route::GroupModeration;
    s.features.groups.moderate.tab = tab;
}

#[test]
fn a_table_layout_round_trips_in_reacts_shape() {
    let stored = r#"{"sorting":[{"id":"date","desc":true}],"columnVisibility":{"status":false,"detail":false},"columnOrder":["date","actions","user","select"],"columnSizing":{"user":300},"columnOrderLocked":true}"#;
    let mut s = State::default();
    let keep = &mut s.features.groups.moderate.grids.0[Tab::Bans as usize];
    keep.put(&Layout::parse(Tab::Bans.format(), Some(stored)));
    // Select and actions keep the edges; a column React cannot hide stays.
    assert_eq!(keep.layout().order, ["select", "date", "user", "detail", "status", "actions"]);
    assert!(keep.table.is_column_hidden("status") && !keep.table.is_column_hidden("detail"));
    assert!(keep.locked);
    let written: Value = serde_json::from_str(&keep.layout().write(Tab::Bans.format(), Some(r#"{"pageSize":50}"#))).unwrap_or_default();
    assert_eq!(written["pageSize"], 50);
    assert_eq!(written["columnSizing"]["user"], 300.0);
    assert_eq!(written["sorting"], json!([{ "id": "date", "desc": true }]));
}

#[test]
fn a_third_press_on_a_header_clears_the_sort() {
    use rune_kit::SortDir;
    let mut s = State::default();
    for (dir, left) in [
        (SortDir::Ascending, Some(SortDir::Ascending)),
        (SortDir::Descending, Some(SortDir::Descending)),
        (SortDir::Ascending, None),
    ] {
        // The kit sets the sort itself before telling us.
        s.features.groups.moderate.grids.0[Tab::Logs as usize].table.set_sort("type", dir);
        kit::pressed(Tab::Logs, &mut s);
        let table = &s.features.groups.moderate.grids.0[Tab::Logs as usize].table;
        assert_eq!(table.sort().map(|(_, dir)| dir), left);
    }
}

#[test]
fn every_invitation_is_listed() {
    let mut s = demo();
    let one = s.features.groups.mine.invited[0].clone();
    s.features.groups.mine.requested.clear();
    s.features.groups.mine.invited =
        (0..18).map(|at| GroupRow { id: format!("grp_{at}"), ..one.clone() }).collect();
    let pending = |s: &State| {
        let lines = mine::view::lines(s);
        lines.iter().filter(|line| matches!(line, mine::view::Line::Pending(_, mine::Kind::Invited))).count()
    };
    assert_eq!(pending(&s), 18);
}

#[test]
fn a_group_lists_its_fullest_rooms_first() {
    let mut s = demo();
    let room = |group: &str, people| mine::Room { group_id: group.into(), people, ..Default::default() };
    s.features.groups.mine.instances = vec![room("grp_a", 3), room("grp_b", 99), room("grp_a", 40), room("grp_a", 0)];
    let people: Vec<i64> = mine::rows::fullest(&s, "grp_a").iter().map(|room| room.people).collect();
    assert_eq!(people, [40, 3, 0]);
}

#[test]
fn one_group_is_not_groups() {
    let said = |count| counted("view.my_groups.group_count", "ui.groups.group_count", count, "{count} group", "{count} groups");
    assert_eq!((said(1).as_str(), said(40).as_str()), ("1 group", "40 groups"));
}

/// The demo has no clock to open it, so the card is opened here. With
/// `GUI_SHOTS=<dir>` also writes PNGs.
#[test]
fn a_resting_pointer_shows_the_event_beside_its_bar() {
    for (name, size, dark) in [("hover", crate::SIZE, true), ("hover-narrow", (880.0, 560.0), false)] {
        let mut s = demo();
        s.dark = dark;
        calendar_view(&mut s, calendar::View::Timeline);
        let mut window = Runtime::new(s, crate::view, size, Env::new(dark, 1.0));
        window.frame(0.0);
        window.frame(1.0);
        window.update(|s, _| {
            let events = &s.features.groups.calendar.events;
            let id = events.iter().find(|event| model::title(event) == "Friday floor");
            let id = id.map(|event| model::id(event).to_owned()).expect("demo event");
            calendar::hover::change(s, &id, true);
            s.features.groups.calendar.hover.open = true;
        });
        window.frame(2.0);
        window.frame(3.0);
        assert!(window.find("event-hover-card").is_some());
        if let Ok(dir) = std::env::var("GUI_SHOTS") {
            shot(&mut window, size, &format!("{dir}/{name}.png"));
        }
    }
}

fn shot(window: &mut Runtime<State>, size: (f32, f32), file: &str) {
    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};
    let gpu = Gpu::try_new(Gpu::instance(), None).expect("gpu");
    let mut renderer = Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT).expect("renderer");
    let (width, height) = (size.0 as u32, size.1 as u32);
    let target = Offscreen::new(&gpu.device, width, height);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, window);
    write_png(std::path::Path::new(file), width, height, &target.read(&gpu.device)).expect("png");
}
