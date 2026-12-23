use rune::{Env, Runtime};

use super::prefs::View;
use super::*;
use crate::shell;

fn window(size: (f32, f32), view: View) -> Runtime<State> {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    s.features.sessions.prefs.view = view;
    s.route = Route::GameLog;
    let mut window = Runtime::new(s, crate::view, size, Env::new(true, 1.0));
    window.frame(0.0);
    window.frame(1.0);
    window
}

#[test]
fn both_views_draw_at_both_sizes() {
    for view in [View::Sessions, View::Table] {
        for size in [crate::SIZE, (880.0, 560.0)] {
            let window = window(size, view);
            let chips = window.find("sessions-chip-all");
            assert!(chips.is_some(), "{view:?} at {size:?}");
        }
    }
}

#[test]
fn a_visit_folds_away_its_arrivals() {
    let mut window = window(crate::SIZE, View::Sessions);
    let open = view::lines(&window.state, 0).len();
    window.update(|s, _| {
        let key = model::session_key(&s.features.sessions.sessions[0]);
        control::toggle_session(s, &key);
    });
    window.frame(2.0);
    assert!(view::lines(&window.state, 0).len() < open);
}

#[test]
fn going_to_the_page_reads_the_settings() {
    let mut window = Runtime::new(State::default(), crate::view, crate::SIZE, Env::new(true, 1.0));
    window.frame(0.0);
    window.update(|s, tx| shell::go(s, Route::GameLog, tx));
    window.frame(1.0);
    assert!(window.state.backend.calls().contains(&"game_log_settings"));
}

#[test]
fn picking_a_type_narrows_and_asks_again() {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    control::toggle_kind(&mut s, "VideoPlay");
    assert_eq!(s.features.sessions.prefs.sessions.kinds, ["VideoPlay"]);
    assert!(s.backend.calls().contains(&"app__game_log_sessions_query"));
}

#[test]
fn a_count_of_one_is_worded_for_one() {
    assert_eq!(view::count("friends_count", 1), "1 friend");
    assert_eq!(view::count("friends_count", 2), "2 friends");
    assert_eq!(view::count("players_count", 1), "1 player");
    assert_eq!(view::count("videos_count", 1), "1 video");
}

#[test]
fn a_narrow_table_leaves_the_detail_the_room() {
    let wide = window(crate::SIZE, View::Table);
    let narrow = window((880.0, 560.0), View::Table);
    assert!(wide.state.features.sessions.table_width >= NARROW);
    assert!(narrow.state.features.sessions.table_width < NARROW);
}

#[test]
fn shift_deletes_without_asking() {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    let row = s.features.sessions.rows.iter().find(|row| model::can_delete(row)).cloned();
    let row = row.unwrap_or_default();
    actions::ask_delete(&mut s, &row);
    assert!(s.ui.confirm.is_some());
    s.ui.confirm = None;
    let mut window = Runtime::new(s, crate::view, crate::SIZE, Env::new(true, 1.0));
    window.update(move |s, tx| {
        shell::modifiers_changed(s, rune::Mods { shift: true, ..rune::Mods::default() }, tx);
        actions::ask_delete(s, &row);
    });
    assert!(window.state.ui.confirm.is_none());
    assert!(window.state.backend.calls().contains(&"app__game_log_entry_delete"));
}

#[test]
fn typing_searches_after_a_pause_without_enter() {
    let mut window = window(crate::SIZE, View::Sessions);
    window.update(|s, _| {
        s.features.sessions.search = rune::TextEdit::new("cafe".to_owned());
        control::typed(s);
    });
    assert!(window.state.backend.calls().contains(&"debounce"));
}
