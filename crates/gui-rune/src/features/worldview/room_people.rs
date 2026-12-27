//! Who of the people I know is in a room.

use rune::El;
use rune_kit::Kit;

use super::instance_data;
use super::instances_model::{Detail, Row};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::detail::{Guest, guest, guests};

/// How long `user` has been in `location`, if their arrival was seen.
fn stayed(s: &State, user: &str, location: &str) -> Option<String> {
    let since = crate::shell::dwell_since(s, user, location)?;
    Some(i18n::duration::text(chrono::Utc::now().timestamp_millis() - since))
}

/// Friends, me and whoever made the room.
fn known(s: &State, room: &Row, detail: Option<&Detail>) -> Vec<Guest> {
    let rooms = &s.features.worldview.rooms;
    let owner = detail.map(|it| it.text("ownerId").to_owned()).filter(|id| !id.is_empty());
    let owner = owner.or_else(|| parse_location(&room.location).user_id).unwrap_or_default();
    let mut people: Vec<(String, String)> = room
        .friends
        .iter()
        .filter_map(|id| s.store.roster.friends.get(id))
        .map(|friend| (friend.id.clone(), friend.name.clone()))
        .collect();
    if room.current {
        if let Some(session) = &s.store.session {
            people.push((s.store.me().to_owned(), session.display_name.clone()));
        }
    }
    if !owner.is_empty() && people.iter().all(|(id, _)| *id != owner) {
        let present = rooms.present.iter().find(|(id, _)| room.current && *id == owner);
        let name = present.map(|(_, name)| name).or_else(|| rooms.creators.get(&owner));
        people.extend(name.filter(|name| !name.is_empty()).map(|name| (owner.clone(), name.clone())));
    }
    people
        .into_iter()
        .map(|(id, name)| {
            let coming = s.store.roster.friends.get(&id).and_then(instance_data::destination).is_some();
            let note = if coming {
                i18n::t("ui.worldview.travelling", "travelling")
            } else {
                stayed(s, &id, &room.location).unwrap_or_default()
            };
            Guest { creator: id == owner, id, name, note }
        })
        .collect()
}

pub fn view(s: &State, k: &Kit, room: &Row, detail: Option<&Detail>) -> Option<El> {
    let chips = known(s, room, detail)
        .iter()
        .map(|it| guest(s, k, format!("person-{}-{}", room.location, it.id), it))
        .collect();
    guests(chips)
}
