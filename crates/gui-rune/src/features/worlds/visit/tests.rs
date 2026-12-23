//! Who may name a room or tie it to an event, and the two dialogs.

use rune::{Cx, El, Env, Runtime, TextEdit};
use serde_json::json;

use super::actions::{may_link_event, may_rename, permissions};
use super::dialogs::{self, Dialog, Event, Kind};
use crate::state::State;
use crate::store::{Load, Session};

const GROUP_ROOM: &str = "wrld_a:1~group(grp_1)~groupAccessType(plus)";

fn signed_in() -> State {
    let mut s = State::default();
    s.store.session = Some(Session {
        user_id: "usr_me".into(),
        user: json!({ "tags": ["system_supporter"] }),
        ..Session::default()
    });
    s
}

#[test]
fn naming_and_linking_need_the_right_permission() {
    let mut s = signed_in();
    assert!(may_rename(&s, "wrld_a:1~hidden(usr_me)"), "my own room, with VRC+");
    assert!(!may_rename(&s, "wrld_a:1~hidden(usr_other)"));
    assert!(!may_rename(&s, GROUP_ROOM), "not known to manage the group");

    // Through a role one holds, not one somebody else holds.
    let group = json!({
        "myMember": { "roleIds": ["r1"], "permissions": [] },
        "roles": [
            { "id": "r1", "permissions": ["group-instance-manage"] },
            { "id": "r2", "permissions": ["group-instance-calendar-link"] },
        ],
    });
    s.features.worlds.room.groups.insert("grp_1".into(), Some(permissions(&group)));
    assert!(may_rename(&s, GROUP_ROOM));
    assert!(!may_link_event(&s, GROUP_ROOM));
    s.features.worlds.room.groups.insert("grp_1".into(), Some(vec!["*".into()]));
    assert!(may_link_event(&s, GROUP_ROOM));

    s.store.session = Some(Session { user_id: "usr_me".into(), ..Session::default() });
    assert!(!may_rename(&s, "wrld_a:1~hidden(usr_me)"), "without VRC+");
}

#[test]
fn only_events_near_now_are_offered_earliest_first() {
    let event = |id: &str, from: &str, to: &str| {
        json!({ "id": id, "title": id, "startsAt": from, "endsAt": to })
    };
    let now = super::super::util::ms("2026-03-05T12:00:00Z");
    let body = json!({ "results": [
        event("later", "2026-03-05T17:00:00Z", "2026-03-05T19:00:00Z"),
        event("running", "2026-03-05T11:00:00Z", "2026-03-05T13:00:00Z"),
        event("old", "2026-03-05T01:00:00Z", "2026-03-05T02:00:00Z"),
        event("far", "2026-03-06T12:00:00Z", "2026-03-06T13:00:00Z"),
    ] });
    let ids: Vec<String> = dialogs::nearby(&body, now).into_iter().map(|e| e.id).collect();
    assert_eq!(ids, ["running", "later"]);
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let k = rune_kit::Kit::neutral(true);
    let mut layer = Vec::new();
    dialogs::overlay(s, &k, &mut layer);
    rune::col().w_full().h_full().children(layer)
}

fn open(kind: Kind) -> Box<Runtime<State>> {
    let mut s = signed_in();
    s.features.worlds.room.dialog = Some(Dialog { location: GROUP_ROOM.into(), kind });
    let view: fn(&State, &mut Cx<State>) -> El = view;
    let mut runtime = Box::new(Runtime::new(s, view, (560.0, 560.0), Env::new(true, 1.0)));
    for at in [0.0, 0.5, 1.0, 2.0] {
        runtime.frame(at);
    }
    runtime
}

fn press(runtime: &mut Runtime<State>, key: &str) {
    let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(2.1);
    runtime.frame(2.2);
}

#[test]
fn saving_a_name_sends_it_and_closes() {
    let mut runtime = open(Kind::Rename { name: Box::new(TextEdit::new("Movie night")) });
    assert!(runtime.find("visit-room-name").is_some());
    press(&mut runtime, "visit-room-save");
    assert!(runtime.state.features.worlds.room.dialog.is_none());
    assert_eq!(runtime.state.backend.calls(), ["app__vrchat_instance_display_name_set"]);
}

#[test]
fn choosing_an_event_links_it_and_closes() {
    let event = Event {
        id: "cal_1".into(),
        title: "Meetup".into(),
        starts: "2026-03-05T11:00:00Z".into(),
    };
    let mut runtime =
        open(Kind::Calendar { load: Load::Ready, events: vec![event], linked: String::new() });
    press(&mut runtime, "visit-event-cal_1");
    assert!(runtime.state.features.worlds.room.dialog.is_none());
    assert_eq!(runtime.state.backend.calls(), ["app__vrchat_instance_calendar_link"]);
}
