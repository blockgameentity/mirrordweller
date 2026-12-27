//! Made-up people and places, so an offline snapshot shows a page the way it
//! looks in use. Nothing here reaches the real app.

pub mod crowd;

use crate::features::now::info::{Instance, Lookup, World};
use crate::state::State;
use crate::store::{Friend, Load, Place, Presence, Session};

const PUG: &str = "wrld_00000000-0000-4000-8000-000000000001";
const ROOFTOP: &str = "wrld_00000000-0000-4000-8000-000000000002";
const LIBRARY: &str = "wrld_00000000-0000-4000-8000-000000000003";

/// Name, status, status text and where they are: a location, `private`,
/// `traveling`, `website` or nothing for offline.
const PEOPLE: &[(&str, &str, &str, &str)] = &[
    ("Miru", "join me", "music worlds tonight", "pug"),
    ("Kestrel", "join me", "", "pug"),
    ("Oda", "active", "", "pug"),
    ("Nim", "active", "photo walk", "rooftop"),
    ("Tavi", "ask me", "drawing, come say hi", "rooftop"),
    ("Juno", "busy", "in a meeting", "private"),
    ("Sable", "active", "", "private"),
    ("Pilot with a really long display name", "active", "", "traveling"),
    ("Wren", "ask me", "", "website"),
    ("Basil", "active", "", ""),
    ("Io", "active", "", ""),
];

fn tag(place: &str) -> Option<String> {
    let owner = "usr_00000000-0000-4000-8000-0000000000aa";
    match place {
        "pug" => Some(format!("{PUG}:12345~hidden({owner})~region(use)")),
        "rooftop" => Some(format!("{ROOFTOP}:67890~friends({owner})~region(eu)")),
        _ => None,
    }
}

fn person(index: usize, (name, status, words, place): (&str, &str, &str, &str)) -> Friend {
    let presence = match place {
        "private" => Presence::InGame(Place::Private),
        "traveling" => Presence::InGame(Place::Traveling),
        "website" => Presence::Website,
        "" => Presence::Offline,
        place => Presence::InGame(tag(place).map_or(Place::Unknown, Place::Instance)),
    };
    Friend {
        id: format!("usr_00000000-0000-4000-8000-{index:012}"),
        name: name.to_owned(),
        status: status.to_owned(),
        status_text: words.to_owned(),
        platform: "standalonewindows".to_owned(),
        presence,
        ..Friend::default()
    }
}

/// Signs a made-up account in, with friends in a few places.
pub fn fill(s: &mut State) {
    crate::features::settings::demo(s);
    crate::features::media::demo(s);
    s.signed_in = true;
    s.store.session = Some(Session {
        user_id: "usr_00000000-0000-4000-8000-0000000000ff".to_owned(),
        display_name: "You".to_owned(),
        ..Session::default()
    });
    crate::features::gallery::demo(s);
    let friends = PEOPLE.iter().enumerate().map(|(index, row)| person(index, *row));
    s.store.roster.friends = friends.map(|friend| (friend.id.clone(), friend)).collect();
    s.store.roster.load = Load::Ready;
    s.store.roster.touch();
    s.store.favorites.load = Load::Ready;
    s.store.connection.realtime = true;
    s.store.connection.game_running = true;

    s.features.now.owner = s.store.me().to_owned();
    let info = &mut s.features.now.info;
    for (id, name, capacity) in
        [(PUG, "The Great Pug", 40), (ROOFTOP, "Midnight Rooftop", 16), (LIBRARY, "Quiet Library", 12)]
    {
        let world = World { name: name.to_owned(), capacity, ..World::default() };
        info.worlds.insert(id.to_owned(), Lookup::Ready(world));
    }
    for (place, users, capacity) in [("pug", 24, 40), ("rooftop", 7, 16)] {
        if let Some(tag) = tag(place) {
            let count = Instance { users: Some(users), capacity: Some(capacity), asked_ms: 0 };
            info.instances.insert(tag, count);
        }
    }
    crate::features::people::demo(s);
    crate::features::favorites::demo(s);
    crate::features::now::players::demo(s);
    crate::features::worldview::demo(s);
    crate::features::feed::demo(s);
    crate::features::sessions::demo(s);
    crate::features::tools::demo(s);
    crate::features::activity::demo(s);
    crate::features::mutual::demo(s);
    crate::features::groups::demo(s);
    crate::features::command::demo(s);
    crate::features::tooldialogs::demo::fill(s);
    crate::features::avatars::demo(s);
    crate::features::avatarview::demo(s);
    crate::features::selfprofile::demo(s);
    crate::features::worlds::demo(s);
    crate::features::themes::demo(s);
    crate::features::dashboard::demo(s);
    // Last: it says where the user is, which another demo would overwrite.
    crate::features::inbox::demo(s);
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use rune::{Env, Runtime};

    use super::*;
    use crate::entitydialog::Kind;
    use crate::{shell, Route};

    #[test]
    fn the_demo_has_friends_that_can_be_joined() {
        let mut s = State::default();
        fill(&mut s);
        let joinable = s.store.roster.friends.values().filter(|f| f.instance().is_some());
        // Tavi is just leaving, so there is nobody to join there.
        assert_eq!(joinable.count(), 4);
        assert_eq!(s.store.roster.by_instance().len(), 2);
    }

    /// The names of `cases` that panic while drawing at `size`.
    fn broken<T: std::fmt::Debug + Copy>(
        cases: &[T],
        size: (f32, f32),
        go: fn(&mut State, T, &mut rune::Tx),
    ) -> Vec<String> {
        let draws = |case: T| {
            let mut s = State::default();
            fill(&mut s);
            let mut window = Runtime::new(s, crate::view, size, Env::new(true, 1.0));
            window.frame(0.0);
            window.update(move |s, tx| go(s, case, tx));
            window.frame(0.0);
            window.frame(1.0);
        };
        cases
            .iter()
            .filter(|case| catch_unwind(AssertUnwindSafe(|| draws(**case))).is_err())
            .map(|case| format!("{case:?} at {size:?}"))
            .collect()
    }

    #[test]
    fn every_page_draws_with_people_in_it() {
        let go = |s: &mut State, route: Route, tx: &mut rune::Tx| shell::go(s, route, tx);
        let mut bad = broken(&Route::ALL, crate::SIZE, go);
        bad.extend(broken(&Route::ALL, (880.0, 560.0), go));
        assert!(bad.is_empty(), "these pages crash: {bad:#?}");
    }

    #[test]
    fn every_kind_of_detail_opens() {
        let kinds = [Kind::User, Kind::World, Kind::Group, Kind::Avatar];
        let open = |s: &mut State, kind: Kind, tx: &mut rune::Tx| {
            let id = match kind {
                Kind::User => "usr_00000000-0000-4000-8000-000000000000",
                Kind::World => PUG,
                Kind::Group => "grp_00000000-0000-4000-8000-000000000001",
                Kind::Avatar => "avtr_00000000-0000-4000-8000-000000000001",
            };
            shell::inspect(s, kind, id, "Someone", tx);
        };
        let mut bad = broken(&kinds, crate::SIZE, open);
        bad.extend(broken(&kinds, (880.0, 560.0), open));
        assert!(bad.is_empty(), "these panels crash: {bad:#?}");
    }
}
