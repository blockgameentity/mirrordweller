//! Instances seen to be closed. React keeps this on its cached location hints:
//! whatever reports an instance with a closing time, the group projection or a
//! page that fetched it, is remembered. One never reopens.

use std::collections::HashSet;

use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct Closed {
    keys: HashSet<String>,
    /// Bumped on every new closing, for lists that cache their rows.
    pub revision: u64,
}

/// `world:instance`, without the access tags.
fn key(location: &str) -> &str {
    location.split('~').next().unwrap_or_default().trim()
}

impl Closed {
    #[must_use]
    pub fn contains(&self, location: &str) -> bool {
        self.keys.contains(key(location))
    }

    /// Records an instance as VRChat or the runtime describes it, a list of
    /// them, or an `{ instances }` wrapper around a list.
    pub fn learn(&mut self, found: &Value) {
        if let Some(rows) = found.as_array() {
            return rows.iter().for_each(|row| self.learn(row));
        }
        if found.get("instances").is_some() {
            return self.learn(&found["instances"]);
        }
        let both = [found, &found["instance"]];
        let closed = both.iter().any(|it| {
            ["closedAt", "closed_at"].iter().any(|name| it[*name].as_str().is_some_and(|at| !at.is_empty()))
                || it["isClosed"].as_bool() == Some(true)
        });
        if !closed {
            return;
        }
        let location = ["location", "tag", "id"]
            .iter()
            .flat_map(|name| both.iter().filter_map(move |it| it[*name].as_str()))
            // A bare instance id names no world.
            .find(|value| value.starts_with("wrld_"));
        if let Some(location) = location {
            if self.keys.insert(key(location).to_owned()) {
                self.revision += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_closed_instance_is_remembered_however_it_was_reported() {
        let mut closed = Closed::default();
        let row = json!({ "location": "wrld_1:2~group(grp_1)", "closedAt": "2026-01-01" });
        closed.learn(&json!({ "instances": [row] }));
        assert!(closed.contains("wrld_1:2~group(grp_1)~region(eu)"));
        assert!(!closed.contains("wrld_1:3"));
        // One fetched on its own, as a page asks for it.
        closed.learn(&json!({ "id": "wrld_1:4", "instanceId": "4", "closedAt": "2026-01-01" }));
        closed.learn(&json!({ "tag": "wrld_1:5", "instance": { "isClosed": true } }));
        closed.learn(&json!({ "location": "wrld_1:6", "closedAt": null }));
        assert!(closed.contains("wrld_1:4") && closed.contains("wrld_1:5"));
        assert!(!closed.contains("wrld_1:6"));
        closed.learn(&json!([]));
        assert!(closed.contains("wrld_1:2"));
        assert_eq!(closed.revision, 3);
    }
}
