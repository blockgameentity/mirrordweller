use rune::{Env, Runtime};
use serde_json::json;

use super::*;
use crate::avatarperformance::{Platform, Rank};
use crate::backend::Backend;

fn window(tab: Tab) -> Runtime<State> {
    let mut s = State { signed_in: true, backend: Backend::default(), ..State::default() };
    s.store.session = Some(crate::store::Session {
        user_id: "usr_00000000-0000-4000-8000-0000000000ff".into(),
        ..Default::default()
    });
    demo(&mut s);
    s.features.avatarview.tab = tab;
    let mut window = Runtime::new(s, crate::view, (1200.0, 1600.0), Env::new(true, 1.0));
    window.frame(0.0);
    window.update(|s, tx| crate::shell::inspect(s, Kind::Avatar, demo::ID, "Moss Fox", tx));
    window.frame(1.0);
    window
}

fn press(window: &mut Runtime<State>, key: &str) {
    let (x, y) = window.find(key).unwrap_or_else(|| panic!("no {key}"));
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    window.frame(2.0);
}

#[test]
fn every_tab_draws_in_the_dock() {
    for (tab, key) in [
        (Tab::Info, "avatar-info"),
        (Tab::Performance, "avatar-performance"),
        (Tab::Gallery, "avatar-gallery"),
        (Tab::Json, "avatar-json"),
    ] {
        let window = window(tab);
        assert!(window.find(key).is_some(), "{key}");
        assert!(window.find("avatar-wear").is_some());
    }
}

#[test]
fn wear_asks_the_host() {
    let mut window = window(Tab::Info);
    press(&mut window, "avatar-wear");
    assert!(window.state.backend.calls().contains(&"app__vrchat_avatar_select"));
}

#[test]
fn a_missing_figure_is_left_out_and_mobile_drops_lights() {
    let stats = json!({"skinnedMeshCount": 6, "lightCount": 1});
    let pc = performance::assess(Platform::Pc, "skinnedMeshCount", &stats).expect("stat");
    assert_eq!(pc.rank, Some(Rank::Medium));
    assert_eq!(pc.limit.as_deref(), Some("16"));
    assert!(performance::assess(Platform::Pc, "boneCount", &stats).is_none());
    assert!(performance::assess(Platform::Android, "lightCount", &stats).is_none());
}

#[test]
fn a_gallery_is_read_in_its_order() {
    let images = gallery::parse(&json!([
        {"id": "b", "order": 2, "url": "u2"},
        {"id": "a", "order": 1, "versions": [{"file": {"url": "u1"}}]},
    ]));
    let ids: Vec<_> = images.iter().map(|it| (it.file_id.as_str(), it.url.as_str())).collect();
    assert_eq!(ids, [("a", "u1"), ("b", "u2")]);
}

#[test]
fn a_deleted_avatar_closes_its_panel() {
    let mut s = State::default();
    demo(&mut s);
    s.dialog.open(Kind::Avatar, demo::ID, "Moss Fox");
    deleted(&mut s, demo::ID);
    assert!(s.dialog.active.is_none());
}

#[test]
fn details_that_arrive_add_no_visit() {
    use crate::store::history::{DETAILS, VISIT};
    let mut window = window(Tab::Info);
    let before = window.state.backend.calls().iter().filter(|it| **it == VISIT).count();
    window.update(|s, _| {
        let avatar = s.features.avatarview.avatar.clone().expect("demo avatar");
        load::loaded(s, avatar, String::new(), false);
    });
    let calls = window.state.backend.calls();
    assert_eq!(calls.iter().filter(|it| **it == VISIT).count(), before);
    assert!(calls.contains(&DETAILS));
}
