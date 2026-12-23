use rune::Tx;
use serde_json::json;

use super::{
    Operation, Status, apply, can_import, demo, import, process, set_kind, set_location, visible,
};
use crate::state::State;

fn state() -> State {
    let mut s = State::default();
    demo(&mut s);
    s
}

fn status(value: serde_json::Value) -> Status {
    serde_json::from_value(value).expect("a status")
}

#[test]
fn only_ids_without_a_row_are_looked_up() {
    let mut s = state();
    assert_eq!(s.features.tools.import.pending().len(), 2);
    process(&mut s);
    let run = s.features.tools.import.run.as_ref().expect("running");
    assert_eq!((run.operation, run.total), (Operation::Hydrate, 2));
    assert!(s.features.tools.import.errors.is_empty());
    assert_eq!(s.backend.calls(), ["app__favorite_import_start"]);
}

#[test]
fn a_group_is_needed_and_changing_place_forgets_it() {
    let mut s = state();
    assert!(!can_import(&s));
    s.features.tools.import.remote_group = "worlds1".into();
    assert!(can_import(&s));
    set_location(&mut s, true);
    assert!(!can_import(&s));
    s.features.tools.import.local_group = Some(2);
    assert!(can_import(&s));
    import(&mut s);
    assert!(!can_import(&s), "one run at a time");
}

#[test]
fn results_are_taken_once_and_failures_listed() {
    let mut s = state();
    s.features.tools.import.rows.clear();
    process(&mut s);
    let first = json!({
        "runId": "r1", "status": "running", "operation": "hydrate", "kind": "world",
        "total": 2, "processed": 1,
        "items": [{ "id": "wrld_a", "state": "succeeded", "message": "",
                    "entity": { "name": "A", "authorName": "me" } }],
    });
    let mut done = first.clone();
    done["status"] = json!("completed");
    done["processed"] = json!(2);
    done["items"].as_array_mut().expect("items").push(
        json!({ "id": "wrld_b", "state": "failed", "message": "private", "entity": null }),
    );
    let mut tx = Tx::default();
    apply(&mut s, &status(first), &mut tx);
    apply(&mut s, &status(done), &mut tx);
    let page = &s.features.tools.import;
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].name, "A");
    assert_eq!(page.errors, "WorldId: wrld_b\nprivate\n\n");
    assert!(page.run.is_none());
}

#[test]
fn leaving_keeps_a_run_going_and_its_results() {
    let mut s = state();
    visible(&mut s, true);
    s.features.tools.import.rows.clear();
    process(&mut s);
    visible(&mut s, false);
    let mut tx = Tx::default();
    let done = json!({
        "runId": "r1", "status": "completed", "operation": "hydrate", "kind": "world",
        "total": 1, "processed": 1,
        "items": [{ "id": "wrld_a", "state": "succeeded", "message": "", "entity": null }],
    });
    apply(&mut s, &status(done), &mut tx);
    visible(&mut s, true);
    assert_eq!(s.features.tools.import.rows.len(), 1);
    assert!(!s.backend.calls().contains(&"app__favorite_import_cancel"));
}

#[test]
fn leaving_an_idle_page_empties_it() {
    let mut s = state();
    visible(&mut s, true);
    visible(&mut s, false);
    let page = &s.features.tools.import;
    assert!(page.rows.is_empty() && page.input.text.is_empty());
}

#[test]
fn another_account_stops_the_run_and_sees_nothing() {
    let mut s = state();
    process(&mut s);
    s.store.session =
        Some(crate::store::Session { user_id: "usr_other".into(), ..Default::default() });
    visible(&mut s, true);
    let page = &s.features.tools.import;
    assert!(page.run.is_none() && page.rows.is_empty() && page.input.text.is_empty());
    assert!(s.backend.calls().contains(&"app__favorite_import_cancel"));
}

#[test]
fn another_kind_does_not_stop_a_run() {
    let mut s = state();
    process(&mut s);
    set_kind(&mut s, crate::favorites::Kind::Avatar);
    assert!(s.features.tools.import.run.is_some());
    assert_eq!(s.features.tools.import.kind, crate::favorites::Kind::World);
}
