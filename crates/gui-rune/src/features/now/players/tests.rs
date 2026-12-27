use rune::{Cx, El, Env, Runtime};

use super::model::{Row, Source, elapsed, sort, source_rows};
use super::{layout, view};
use crate::state::State;

fn source(id: &str, name: &str, joined_ms: i64) -> Source {
    Source { user_id: id.into(), name: name.into(), joined_ms }
}

#[test]
fn i_am_listed_first_with_the_time_i_arrived_and_nobody_twice() {
    let players = [source("usr_a", "Ada", 5), source("usr_me", "Me", 9), source("usr_a", "Ada", 6)];
    let rows = source_rows(&players, "usr_me", "Me", true, 100);
    assert_eq!(rows, [source("usr_me", "Me", 100), source("usr_a", "Ada", 5)]);
    // Without player facts the log is shown as it is.
    let rows = source_rows(&players, "usr_me", "Me", false, 100);
    assert_eq!(rows[0].user_id, "usr_a");
    assert_eq!(rows.len(), 2);
    // Never invented when the log did not see me.
    assert_eq!(source_rows(&players[..1], "usr_me", "Me", true, 100).len(), 1);
}

#[test]
fn rows_without_a_mutual_count_stay_last_in_both_directions() {
    let row = |name: &str| Row { name: name.into(), ..Row::default() };
    let count = |row: &Row| match row.name.as_str() {
        "one" => Some(1),
        "two" => Some(2),
        _ => None,
    };
    for (descending, expected) in [(true, ["two", "one", "none"]), (false, ["one", "two", "none"])] {
        let mut rows = vec![row("none"), row("one"), row("two")];
        sort(&mut rows, "mutualFriends", descending, 0, count);
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), expected);
    }
}

#[test]
fn time_in_the_instance_reads_down_to_seconds() {
    assert_eq!(elapsed(9_000), "9s");
    assert_eq!(elapsed(65_000), "1m 5s");
    assert_eq!(elapsed(3_660_000), "1h 1m");
}

#[test]
fn the_saved_layout_comes_back_in_the_web_shape() {
    let mut s = State::default();
    layout::apply(
        &mut s,
        Some(r#"{"sorting":[{"id":"rank","desc":false}],"columnVisibility":{"note":false,"groupRoles":true}}"#),
    );
    let table = &s.features.now.players.layout.table;
    assert!(table.is_column_hidden("note"));
    assert!(!table.is_column_hidden("groupRoles"));
    let saved = layout::encode(&s.features.now.players.layout);
    assert!(saved.contains(r#""id":"rank""#), "{saved}");
    assert!(saved.contains(r#""note":false"#), "{saved}");
}

#[test]
fn group_roles_are_hidden_until_asked_for() {
    assert!(State::default().features.now.players.layout.table.is_column_hidden("groupRoles"));
}

fn frame(state: State) -> Runtime<State> {
    fn draw(s: &State, _: &mut Cx<State>) -> El {
        let k = rune_kit::Kit::neutral(true);
        let mut layer = Vec::new();
        let page = view::page(s, &k, &mut layer);
        rune::el().w_full().h_full().child(page).children(layer)
    }
    let mut runtime = Runtime::new(state, draw, (880.0, 560.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime
}

#[test]
fn a_closed_game_explains_itself() {
    let runtime = frame(State::default());
    assert!(runtime.find("players-empty").is_some());
}

#[test]
fn a_friend_has_the_links_last_seen_in_their_bio() {
    let mut s = State::default();
    s.features.now.live.game_running = true;
    let players = &mut s.features.now.players;
    players.location = "wrld_a:1".into();
    players.players = vec![source("usr_a", "Ada", 1), source("usr_b", "Bo", 2)];
    assert!(super::rows::all(&s).iter().all(|row| row.bio_links.is_empty()));
    s.features.now.players.links.insert("usr_a".into(), vec!["https://example.com".into()]);
    let rows = super::rows::all(&s);
    let links = |id: &str| rows.iter().find(|row| row.user_id == id).unwrap().bio_links.len();
    assert_eq!((links("usr_a"), links("usr_b")), (1, 0));
}

#[test]
fn a_right_click_on_a_player_offers_what_can_be_done() {
    let mut s = State::default();
    s.features.now.live.game_running = true;
    s.features.now.players.location = "wrld_a:1".into();
    s.features.now.players.players = vec![source("usr_a", "Ada", 1)];
    let target = crate::features::now::places::Target::Player { id: "usr_a".into(), name: "Ada".into() };
    s.features.now.places.menu = Some((target, rune::PointerPress { x: 200.0, y: 200.0 }));
    let runtime = frame(s);
    assert!(runtime.find("now-menu-anchor").is_some());
}

#[test]
fn players_in_the_instance_get_a_table() {
    let mut s = State::default();
    s.features.now.live.game_running = true;
    s.features.now.players.location = "wrld_a:1~region(eu)".into();
    s.features.now.players.players = vec![source("usr_a", "Ada", 1)];
    let runtime = frame(s);
    assert!(runtime.find("players-header").is_some());
    assert!(runtime.find("players-scope").is_some());
    assert!(runtime.find("players-empty").is_none());
}
