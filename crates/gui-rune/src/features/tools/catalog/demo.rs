//! Made-up rows for looking at the page offline.

use serde_json::json;

use super::status::{Backup, Item, Launcher, Status};
use crate::state::State;

pub fn demo(s: &mut State) {
    let item = |id: &str, label: &str, detail: &str, on| Item {
        id: id.to_owned(),
        label: label.to_owned(),
        detail: detail.to_owned(),
        on,
    };
    let catalog = &mut s.features.tools.catalog;
    catalog.quick = vec!["chatbox".into(), "vrchat-log".into()];
    catalog.recent = vec!["gallery".into(), "vrchat-log".into(), "profile-backup".into()];
    catalog.status = Status {
        time_rules: vec![
            item("t1", "Sleep hours", "01:00 - 08:00 / Every day", true),
            item("t2", "Work", "09:00 - 17:00 / Monday, Friday", false),
        ],
        context_rules: Vec::new(),
        auto_invite: Some(false),
        launcher: Some(Launcher {
            on: true,
            apps: vec![item("a1", "OSC router", "All", true)],
        }),
        backup: Some(Backup { on: true, has_target: true, last: Some("2026-12-21T19:05:00Z".into()) }),
        connections: 2,
        recorder: json!({"state": "unreachable"}),
        bundles: 3,
    };
}
