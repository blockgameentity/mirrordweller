use rune::{Env, Runtime};

use super::*;
use crate::backend::Backend;

fn window(view: layout::View) -> Runtime<State> {
    let mut s = State { signed_in: true, backend: Backend::default(), ..State::default() };
    s.store.session = Some(crate::store::Session {
        user_id: "usr_00000000-0000-4000-8000-0000000000ff".into(),
        ..Default::default()
    });
    demo(&mut s);
    s.features.avatars.view = view;
    s.route = Route::MyAvatars;
    let mut window = Runtime::new(s, crate::view, (1200.0, 760.0), Env::new(true, 1.0));
    window.frame(0.0);
    window.frame(1.0);
    window
}

fn press(window: &mut Runtime<State>, key: &str) {
    let (x, y) = window.find(key).unwrap_or_else(|| panic!("no {key}"));
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    window.frame(2.0);
}

const SECOND: &str = "avtr_00000000-0000-4000-8000-000000000002";

#[test]
fn wear_on_a_card_asks_the_host_and_the_worn_one_has_no_button() {
    let mut window = window(layout::View::Grid);
    assert!(window.find(&format!("avatar-wear-{}", demo::WORN)).is_none());
    press(&mut window, &format!("avatar-wear-{SECOND}"));
    assert!(window.state.backend.calls().contains(&"app__vrchat_avatar_select"));
}

#[test]
fn pressing_a_card_opens_the_panel_without_wearing() {
    let mut window = window(layout::View::Grid);
    press(&mut window, &format!("avatar-face-{SECOND}"));
    let active = window.state.dialog.active.as_ref().map(|it| it.entity_id.clone());
    assert_eq!(active.as_deref(), Some(SECOND));
    assert!(!window.state.backend.calls().contains(&"app__vrchat_avatar_select"));
}

#[test]
fn the_table_draws_the_rows_it_filtered() {
    let mut window = window(layout::View::Table);
    assert!(window.find(&format!("avatar-row-wear-{SECOND}")).is_some());
    window.update(|s, _| {
        s.features.avatars.filters.release = model::Release::Public;
        refilter(s);
    });
    window.frame(2.0);
    assert!(window.find(&format!("avatar-row-wear-{SECOND}")).is_none());
}

#[test]
fn a_rename_reaches_the_list() {
    let mut s = State::default();
    demo(&mut s);
    let id = s.features.avatars.rows[0].id.clone();
    changed(&mut s, &serde_json::json!({ "id": id, "name": "Zed" }));
    assert_eq!(row(&s, &id).map(|it| it.name.as_str()), Some("Zed"));
}

#[test]
fn a_column_dragged_wider_is_written_shortly_after() {
    let mut window = window(layout::View::Table);
    window.update(|s, _| {
        let kept = layout::encode(&s.features.avatars.table.table);
        layout::mark_read(s, kept);
    });
    window.frame(2.0);
    let (x, y) = window.find("resize").expect("a column edge");
    window.pointer_down(x, y);
    window.pointer_move(x + 40.0, y);
    window.pointer_up(x + 40.0, y);
    window.frame(3.0);
    let calls = window.state.backend.calls();
    let waits = calls.iter().filter(|it| **it == "my_avatars_table_save_delay");
    assert_eq!(waits.count(), 1, "{calls:?}");
}
