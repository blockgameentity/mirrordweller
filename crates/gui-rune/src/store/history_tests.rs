use rune::{Env, Runtime};
use serde_json::json;

use super::*;
use crate::backend::Backend;

const ME: &str = "usr_00000000-0000-4000-8000-0000000000ff";

fn window() -> Runtime<State> {
    let mut s = State { signed_in: true, backend: Backend::default(), ..State::default() };
    s.store.session = Some(crate::store::Session { user_id: ME.into(), ..Default::default() });
    let mut window = Runtime::new(s, crate::view, (1200.0, 800.0), Env::new(true, 1.0));
    window.frame(0.0);
    window
}

fn open(window: &mut Runtime<State>, kind: Kind, id: &'static str) {
    window.update(move |s, tx| crate::shell::inspect(s, kind, id, "Name", tx));
}

fn count(window: &Runtime<State>, call: &str) -> usize {
    window.state.backend.calls().iter().filter(|it| **it == call).count()
}

#[test]
fn opening_each_kind_records_one_visit() {
    for (kind, id) in [
        (Kind::User, "usr_a"),
        (Kind::World, "wrld_a:123~region(eu)"),
        (Kind::Group, "grp_a"),
        (Kind::Avatar, "avtr_a"),
    ] {
        let mut window = window();
        open(&mut window, kind, id);
        // The panel already showing is not opened again.
        open(&mut window, kind, id);
        assert_eq!(count(&window, VISIT), 1, "{kind:?}");
    }
}

#[test]
fn details_and_going_back_add_no_visit() {
    let mut window = window();
    open(&mut window, Kind::Group, "grp_a");
    open(&mut window, Kind::Avatar, "avtr_a");
    window.update(crate::shell::back);
    window.update(|s, _| {
        for kind in [Kind::User, Kind::World, Kind::Group, Kind::Avatar] {
            details(s, kind, "some_id", "Name", &json!({}));
        }
    });
    assert_eq!(count(&window, VISIT), 2);
    assert_eq!(count(&window, DETAILS), 4);
    // Search offers each of them again.
    assert_eq!(count(&window, "quick_search_history_seen"), 4);
}

#[test]
fn my_own_profile_and_nameless_details_are_left_out() {
    let mut window = window();
    open(&mut window, Kind::User, ME);
    window.update(|s, _| details(s, Kind::World, "wrld_a", " ", &json!({})));
    window.update(|s, _| details(s, Kind::User, ME, "Me", &json!({})));
    assert_eq!(count(&window, "quick_search_history_seen"), 0);
    assert_eq!(count(&window, VISIT) + count(&window, DETAILS), 0);
}

#[test]
fn each_kind_takes_the_picture_react_takes() {
    let entity = json!({
        "iconUrl": "icon", "bannerUrl": "banner",
        "thumbnailImageUrl": "thumb", "imageUrl": "image",
    });
    assert_eq!(picture(Kind::User, &entity), "icon");
    assert_eq!(picture(Kind::World, &entity), "thumb");
    assert_eq!(picture(Kind::Avatar, &entity), "thumb");
    assert_eq!(picture(Kind::Group, &entity), "icon");
    assert_eq!(picture(Kind::Group, &json!({"iconUrl": "", "bannerUrl": "banner"})), "banner");
    assert_eq!(entity_id(Kind::World, "wrld_a:123"), "wrld_a");
}

#[test]
fn recently_viewed_reads_again_for_an_entry_it_does_not_show() {
    let mut window = window();
    window.update(|s, tx| crate::shell::go(s, crate::state::Route::BrowseHistory, tx));
    let queries = count(&window, "app__browse_history_query");
    window.update(|s, _| {
        let kind = BrowseHistoryEntityKind::World;
        crate::features::worlds::history_recorded(s, kind, "wrld_a", "Name", "");
    });
    assert_eq!(count(&window, "app__browse_history_query"), queries + 1);
}
