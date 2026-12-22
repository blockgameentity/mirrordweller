use chrono::{Duration, Utc};
use serde_json::json;

use super::history_model::{self as model, PlayerEvent, Sort, Visit};
use super::{boop, history_view, launch, templates};
use crate::entitydialog::Kind;
use crate::state::State;

fn run(f: impl FnOnce(&mut State, &mut rune::Tx) + 'static) -> State {
    let size = (1000.0, 700.0);
    let mut rt = rune::Runtime::new(State::default(), crate::view, size, rune::Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.state.clone()
}

#[test]
fn the_entry_points_open_their_dialogs_and_ask_the_host() {
    let s = run(|s, tx| super::invite_to_instance(s, "wrld_1:2", Vec::new(), tx));
    assert!(s.features.invites.invite.is_some());

    let s = run(|s, tx| super::invite_to_instance(s, "wrld_1:2", vec!["usr_a".into()], tx));
    assert!(s.features.invites.invite.is_none());
    assert_eq!(s.backend.calls(), ["app__instance_invite_batch"]);

    let s = run(|s, tx| super::invite_to_instance(s, "private", Vec::new(), tx));
    assert!(s.features.invites.invite.is_none() && s.backend.calls().is_empty());

    let s = run(|s, tx| super::request_invite(s, "usr_a", "A", false, tx));
    assert!(s.features.invites.compose.is_none());
    assert_eq!(s.backend.calls(), ["app__vrchat_request_invite_send"]);

    let s = run(|s, tx| super::launch(s, "wrld_1:2", tx));
    assert!(s.features.invites.launch.is_some());
    assert_eq!(s.backend.calls(), ["app__vrchat_instance_short_name_get"]);

    let s = run(|s, tx| super::boop(s, "usr_a", "A", tx));
    assert!(s.features.invites.boop.is_some());

    let s = run(|s, tx| super::previous_instances(s, Kind::World, "wrld_1", "Home", tx));
    assert_eq!(s.backend.calls(), ["app__game_log_previous_instances"]);
}

#[test]
fn templates_are_read_in_any_shape_and_cool_down_for_an_hour() {
    let rows = templates::parse(&json!({ "messages": [
        { "slot": 1, "message": "b" },
        { "slot": "0", "text": "a" },
    ] }));
    assert_eq!(rows.iter().map(|r| r.message.as_str()).collect::<Vec<_>>(), ["a", "b"]);

    let now = Utc::now();
    let recent = (now - Duration::minutes(10)).to_rfc3339();
    assert_eq!(templates::cooldown(&recent, now).as_deref(), Some("50m"));
    let old = (now - Duration::hours(2)).to_rfc3339();
    assert_eq!(templates::cooldown(&old, now), None);
    assert_eq!(templates::cooldown("", now), None);
}

#[test]
fn recent_boop_emojis_keep_their_order_without_repeats() {
    let raw = json!([
        { "kind": "file", "id": "file_1", "imageUrl": "https://x/1", "name": "" },
        { "kind": "default", "id": "default_can't_see" },
        { "kind": "file", "id": "file_1", "imageUrl": "https://x/1", "name": "" },
        { "kind": "inventory", "id": "inv_1", "imageUrl": "" },
    ])
    .to_string();
    let recent = boop::parse_recent(&raw);
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[1].name, "Can't see");
}

#[test]
fn a_launch_address_names_the_instance_and_its_token() {
    assert_eq!(launch::launch_location("wrld_1:2~private(usr_a)"), "wrld_1:2~private(usr_a)");
    assert_eq!(launch::build_url("wrld_1:2", ""), "vrchat://launch?id=wrld_1:2");
    assert_eq!(launch::build_url("wrld_1:2", "ab"), "vrchat://launch?id=wrld_1:2&shortName=ab");
}

fn visit(at: &str, time: i64, world: &str) -> Visit {
    Visit {
        created_at: at.to_owned(),
        location: "wrld_1:2".to_owned(),
        time,
        world_name: world.to_owned(),
        ..Visit::default()
    }
}

#[test]
fn past_instances_sort_and_search() {
    let visits = [
        visit("2026-01-01T10:00:00Z", 5, "Beta"),
        visit("2026-01-02T10:00:00Z", 1, "Alpha"),
    ];
    let none = |_: &Visit| String::new();
    assert_eq!(model::shown(&visits, "", Sort::Date, true, none), [1, 0]);
    assert_eq!(model::shown(&visits, "", Sort::Duration, false, none), [1, 0]);
    assert_eq!(model::shown(&visits, "alp", Sort::Date, true, none), [1]);
    assert_eq!(history_view::next_sort(Sort::Date, true, Sort::Date), (Sort::Date, false));
    assert_eq!(history_view::next_sort(Sort::Date, false, Sort::Date), (Sort::None, true));
}

#[test]
fn a_person_who_rejoined_is_one_line() {
    let event = |row_id, at: &str, time, kind: &str| PlayerEvent {
        row_id,
        created_at: at.to_owned(),
        name: "A".to_owned(),
        user_id: "usr_a".to_owned(),
        time,
        kind: kind.to_owned(),
    };
    let players = model::players(&[
        event(1, "2026-01-01T10:00:00Z", 0, "OnPlayerJoined"),
        event(2, "2026-01-01T10:01:00Z", 60_000, "OnPlayerLeft"),
        event(3, "2026-01-01T10:02:00Z", 0, "OnPlayerJoined"),
        event(4, "2026-01-01T10:05:00Z", 180_000, "OnPlayerLeft"),
    ]);
    assert_eq!(players.len(), 1);
    assert_eq!((players[0].visits, players[0].time), (2, 240_000));
    assert_eq!(players[0].left_ms - players[0].joined_ms, 300_000);
}

#[test]
fn the_timeline_cuts_others_to_the_time_the_user_was_there() {
    let row = |left: i64, id: &str, time: i64| (left, id.to_owned(), id.to_owned(), time);
    let stays = model::stays(
        &[row(2_000_000, "me", 1_000_000), row(3_000_000, "other", 2_500_000)],
        Some((1_000_000, 2_000_000)),
        "me",
    );
    let other = stays.iter().find(|stay| stay.user_id == "other").unwrap();
    assert_eq!((other.from_ms, other.to_ms), (1_000_000, 2_000_000));
    assert!(model::stays(&[row(2_000_000, "other", 5)], Some((0, 1)), "me").is_empty());
}
