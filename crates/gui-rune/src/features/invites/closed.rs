//! Group instances VRChat says are closed: nobody can be invited or sent there.

use serde_json::Value;

use crate::backend::events::Event;
use crate::state::State;

use super::launch::launch_location;

fn first<'a>(row: &'a Value, key: &str) -> &'a str {
    [&row[key], &row["instance"][key]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

pub(super) fn on_event(s: &mut State, event: &Event, _tx: &mut rune::Tx) {
    if event.name == "runtimeGroupInstancesProjection" {
        apply(s, &event.payload);
    }
}

fn apply(s: &mut State, payload: &Value) {
    let closed = &mut s.features.invites.closed;
    if payload["status"] == "idle" && payload["userId"].as_str().unwrap_or("").is_empty() {
        closed.clear();
        return;
    }
    let body = &payload["instances"];
    let Some(rows) = body.get("instances").unwrap_or(body).as_array() else { return };
    closed.clear();
    for row in rows.iter().filter(|row| !first(row, "closedAt").is_empty()) {
        let location = ["location", "tag"]
            .iter()
            .map(|key| first(row, key))
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        if !location.is_empty() {
            closed.insert(launch_location(location));
        }
    }
}

/// Whether the instance at `location` has been closed.
pub(super) fn is_closed(s: &State, location: &str) -> bool {
    s.features.invites.closed.contains(&launch_location(location))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_instance_cannot_be_shared() {
        let mut s = State::default();
        let row = serde_json::json!({ "location": "wrld_1:2~group(grp_1)", "closedAt": "2026-01-01" });
        apply(&mut s, &serde_json::json!({ "status": "running", "instances": [row] }));
        assert!(is_closed(&s, "wrld_1:2~group(grp_1)"));
        assert!(!super::super::common::may_invite(&s, "wrld_1:2~group(grp_1)"));
        assert!(super::super::common::may_invite(&s, "wrld_1:3~group(grp_1)"));
    }
}
