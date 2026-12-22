//! Moderation behaviour a user would notice.

use serde_json::json;

use super::{data, refilter};
use crate::features::people::tests::signed_in;
use crate::state::Route;

#[test]
fn rows_are_newest_first_and_follow_the_type_filter() {
    let mut s = signed_in(Route::Moderation);
    s.features.people.moderation.rows = data::rows(&json!({ "rows": [
        { "id": "1", "type": "mute", "targetDisplayName": "Ada", "created": "2026-01-01T00:00:00Z" },
        { "id": "2", "type": "block", "targetDisplayName": "Bea", "created": "2026-02-01T00:00:00Z" },
    ]}));
    refilter(&mut s);
    let ids = |s: &crate::state::State| -> Vec<String> {
        let m = &s.features.people.moderation;
        (0..m.shown.len()).filter_map(|at| m.row(at)).map(|r| r.id.clone()).collect()
    };
    assert_eq!(ids(&s), ["2", "1"]);
    s.features.people.moderation.types = vec!["mute".into()];
    refilter(&mut s);
    assert_eq!(ids(&s), ["1"]);
}
