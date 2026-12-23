//! Made-up moderations for offline snapshots.

use super::refilter;
use crate::moderation::{Row, TYPES};
use crate::state::State;
use crate::store::Load;

const PEOPLE: &[&str] = &[
    "Gale", "Loud Visitor", "Ivo", "A visitor with a very long display name indeed", "Pax",
    "Quill", "Rumble", "Sprocket", "Tinsel",
];

pub fn demo(s: &mut State, owner: String) {
    let mine = s.store.session.as_ref().map(|it| it.display_name.clone()).unwrap_or_default();
    let moderation = &mut s.features.people.moderation;
    moderation.owner = owner.clone();
    moderation.load = Load::Ready;
    moderation.rows = PEOPLE
        .iter()
        .enumerate()
        .map(|(at, name)| Row {
            id: format!("pmod_{at}"),
            moderation_type: TYPES[at % TYPES.len()].to_owned(),
            source_user_id: owner.clone(),
            source_display_name: mine.clone(),
            target_user_id: format!("usr_00000000-0000-4000-8000-{:012}", 100 + at),
            target_display_name: (*name).to_owned(),
            created: format!("2026-{:02}-{:02}T20:05:00.000Z", 12 - at, 3 + at * 2),
        })
        .collect();
    refilter(s);
}
