//! The panel drawn from made-up data.

use serde_json::json;

use super::*;
use crate::state::State;

const SIZE: (f32, f32) = (1100.0, 900.0);

fn run(state: State, f: impl FnOnce(&mut State, &mut rune::Tx) + 'static) -> State {
    let mut rt = rune::Runtime::new(state, crate::view, SIZE, rune::Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.state.clone()
}

fn shown_world() -> State {
    let mut s = run(State::default(), |s, tx| crate::shell::inspect(s, Kind::World, "wrld_a", "Test", tx));
    s.signed_in = true;
    s.features.worldview.load = Load::Ready;
    s.features.worldview.world = model::World::parse(json!({
        "id": "wrld_a", "name": "Test world", "authorName": "Someone", "capacity": 32,
        "description": "A place.", "storeId": "stor_a",
        "instances": [["1~region(us)", 3]],
    }));
    s
}

fn drawn(state: State, key: &str) -> bool {
    let mut rt = rune::Runtime::new(state, crate::view, SIZE, rune::Env::new(true, 1.0));
    rt.frame(0.0);
    rt.find(key).is_some()
}

#[test]
fn opening_a_world_asks_for_it() {
    let s = run(State::default(), |s, tx| {
        crate::shell::inspect(s, Kind::World, "wrld_a:7~region(eu)", "Test", tx);
    });
    assert_eq!(s.features.worldview.id, "wrld_a");
    assert_eq!(s.features.worldview.location, "wrld_a:7~region(eu)");
    assert!(s.backend.calls().contains(&"world_get"));
}

#[test]
fn every_tab_draws() {
    let s = shown_world();
    for (tab, key) in [
        (Tab::Instances, "world-rooms"),
        (Tab::Visits, "world-visits"),
        (Tab::Screenshots, "world-shots"),
        (Tab::Info, "world-info"),
        (Tab::Store, "world-store"),
        (Tab::Json, "world-json"),
    ] {
        let mut s = s.clone();
        s.features.worldview.tab = tab;
        assert!(drawn(s, key), "{key}");
    }
}

#[test]
fn every_dialog_draws() {
    let s = shown_world();
    for kind in [edit::Kind::Details, edit::Kind::Tags, edit::Kind::Domains] {
        let mut s = s.clone();
        edit::open(&mut s, kind);
        assert!(drawn(s, "world-edit-cancel"), "{kind:?}");
    }
    for legacy in [false, true] {
        let mut s = s.clone();
        s.features.worldview.create = Some(create_model::Form {
            access: "group".into(),
            ready: true,
            legacy,
            ..Default::default()
        });
        let key = if legacy { "create-more-button" } else { "create-cancel" };
        assert!(drawn(s, key), "legacy {legacy}");
    }
}

#[test]
fn new_instance_shows_the_world_and_opens_the_form() {
    let s = run(State::default(), |s, tx| new_instance(s, "wrld_b", "Elsewhere", true, tx));
    assert_eq!(s.features.worldview.id, "wrld_b");
    assert!(s.features.worldview.create.as_ref().is_some_and(|form| form.self_invite));
    assert_eq!(s.dialog.active.as_ref().map(|it| it.title.as_str()), Some("Elsewhere"));
}

#[test]
fn a_world_that_will_not_load_offers_its_id() {
    let mut s = shown_world();
    s.features.worldview.world = None;
    s.features.worldview.load = Load::Failed("World not found".into());
    assert!(drawn(s, "world-error-copy"));
}

#[test]
fn a_category_without_a_translation_keeps_its_name() {
    assert_eq!(instance_data::option_label("category_options", "Unheard Of"), "Unheard Of");
}

#[test]
fn a_callers_choices_beat_the_remembered_ones() {
    let preset = Preset {
        group_id: Some("grp_a".into()),
        group_name: Some("Readers".into()),
        group_access: Some("members".into()),
        region: Some("eu".into()),
        ..Preset::default()
    };
    let mut form = create_model::Form { access: "invite".into(), ..Default::default() };
    preset.apply(&mut form);
    assert_eq!((form.access.as_str(), form.group_id.text.as_str()), ("group", "grp_a"));
    assert_eq!((form.group_access.as_str(), form.region.as_str()), ("members", "Europe"));
    assert_eq!(form.groups, [("grp_a".to_owned(), "Readers".to_owned())]);
}

#[test]
fn the_cropper_and_the_hover_card_draw_without_a_world_open() {
    let mut s = State { signed_in: true, ..State::default() };
    crop::sample(&mut s);
    assert!(drawn(s.clone(), "crop-cancel"));
    s.features.gallery.editor = None;
    hover::sample(&mut s, "anywhere", "wrld_a");
    assert!(drawn(s, "world-hover-card"));
}

#[test]
fn friends_with_odd_or_missing_rooms_do_not_break_the_list() {
    use crate::store::{Friend, Place, Presence};
    let travelling = Presence::InGame(Place::Traveling);
    let mut s = shown_world();
    let destinations = [
        None,
        Some(json!(null)),
        Some(json!(7)),
        Some(json!("")),
        Some(json!("private")),
        Some(json!("wrld_a")),
        Some(json!("wrld_a:")),
        Some(json!("wrld_a:~")),
        Some(json!("wrld_a:é~region(")),
        Some(json!("wrld_a:5~group)x(~hidden(é")),
    ];
    for (at, to) in destinations.into_iter().enumerate() {
        let mut friend = Friend { id: format!("usr_{at}"), presence: travelling.clone(), ..Friend::default() };
        if let Some(to) = to {
            std::sync::Arc::make_mut(&mut friend.extra).insert("travelingToLocation".into(), to);
        }
        s.store.roster.friends.insert(friend.id.clone(), friend);
    }
    let tags: Vec<String> = instance_data::listed(&s).into_iter().map(|row| row.location).collect();
    assert!(tags.iter().all(|tag| !tag.ends_with(':')), "{tags:?}");
    assert!(drawn(s, "world-rooms"));
}
