//! Made-up rows for offline snapshots. Nothing here reaches the real app.

use serde_json::{Value, json};

use super::list::row::{Extras, Stats};
use crate::state::State;

/// Fills the three pages from the made-up friends already in the store.
pub fn demo(s: &mut State) {
    let me = s.store.me().to_owned();
    let mut ids: Vec<String> = s.store.roster.friends.keys().cloned().collect();
    ids.sort();
    let mut extras = Extras::default();
    for (at, id) in ids.iter().enumerate() {
        let n = at as i64;
        let stats = Stats {
            joins: 3 + (n * 17) % 90,
            time: (n * 7 + 1) * 3_600_000,
            last_seen: format!("2026-{:02}-{:02}T18:30:00.000Z", 1 + at % 12, 1 + (at * 5) % 27),
            mutual: (n * 13) % 40,
            mutual_opted_out: at == 5,
        };
        extras.stats.insert(id.clone(), stats);
    }
    if let Some(id) = ids.first() {
        extras.memos.insert(id.clone(), "Met at a music world".to_owned());
    }

    // Lowest first: New User, User, Known User, Trusted User.
    let ranks = ["system_trust_basic", "system_trust_known", "system_trust_trusted", "system_trust_veteran"];
    for (at, id) in ids.iter().enumerate() {
        let Some(friend) = s.store.roster.friends.get_mut(id) else { continue };
        let seen = extras.stats.get(id).map(|stats| stats.last_seen.clone()).unwrap_or_default();
        let rank = ranks[at % ranks.len()];
        let language = ["language_eng", "language_jpn", "language_deu", "language_fra"][at % 4];
        let record = json!({
            "$friendNumber": at + 1,
            "tags": [rank, language],
            "date_joined": format!("20{}-{:02}-14", 18 + at % 7, 1 + at % 12),
            "last_activity": seen,
            "last_login": seen,
        });
        if let Value::Object(fields) = record {
            std::sync::Arc::make_mut(&mut friend.extra).extend(fields);
        }
    }
    s.store.roster.touch();
    let list = &mut s.features.people.list;
    list.owner = me.clone();
    list.extras = extras;
    super::list::rebuild(s);

    super::log::demo(s, me.clone());
    super::moderation::demo(s, me);
}
