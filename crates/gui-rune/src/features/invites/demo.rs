//! Made-up dialogs for offline snapshots.

use crate::entitydialog::Kind;
use crate::features::worlds::visit::{Details as VisitDetails, Player, Stay};
use crate::state::State;
use crate::store::Load;

use super::history::History;
use super::history_model::Visit;
use super::launch::{Details, Launch};
use super::templates::{List, Manager, MessageKind, Template};
use super::{boop, invite};

fn here() -> &'static str {
    "wrld_00000000-0000-4000-8000-000000000001:12345~hidden(usr_00000000-0000-4000-8000-0000000000aa)~region(use)"
}

pub fn demo_invite(s: &mut State) {
    let friend = |n: usize| format!("usr_00000000-0000-4000-8000-{n:012}");
    s.features.invites.invite = Some(invite::Dialog {
        generation: s.features.invites.next(),
        location: here().to_owned(),
        short_name: String::new(),
        world_name: "The Great Pug".to_owned(),
        selected: vec![friend(3), friend(9)],
        query: rune::TextEdit::default(),
        sending: false,
        here: vec![friend(0), friend(1), friend(2)],
    });
}

pub fn demo_boop(s: &mut State) {
    s.features.invites.boop = Some(boop::Boop {
        generation: s.features.invites.next(),
        user_id: "usr_00000000-0000-4000-8000-000000000000".to_owned(),
        name: "Miru".to_owned(),
        ..boop::Boop::default()
    });
}

pub fn demo_launch(s: &mut State) {
    s.features.invites.launch = Some(Launch {
        generation: s.features.invites.next(),
        tag: here().to_owned(),
        game_running: true,
        details: Some(Details {
            location: super::launch::launch_location(here()),
            url: "https://vrchat.com/home/launch?worldId=wrld_00000000".to_owned(),
            short_url: "https://vrch.at/abcd1234".to_owned(),
            short_name: "abcd1234".to_owned(),
            token: "abcd1234".to_owned(),
            world_name: "The Great Pug".to_owned(),
        }),
        ..Launch::default()
    });
}

pub fn demo_past_instances(s: &mut State) {
    let visit = |day: u32, hours: i64, world: &str, tag: &str| Visit {
        created_at: format!("2026-12-{day:02}T20:15:00Z"),
        location: tag.to_owned(),
        time: hours * 3_600_000,
        world_name: world.to_owned(),
        ..Visit::default()
    };
    s.features.invites.history = Some(History {
        generation: s.features.invites.next(),
        kind: Kind::World,
        id: "wrld_00000000-0000-4000-8000-000000000001".to_owned(),
        title: "The Great Pug".to_owned(),
        load: Load::Ready,
        visits: vec![
            visit(20, 3, "The Great Pug", "wrld_00000000-0000-4000-8000-000000000001:12345~hidden(usr_00000000-0000-4000-8000-000000000000)~region(use)"),
            visit(18, 1, "The Great Pug", "wrld_00000000-0000-4000-8000-000000000001:222~group(grp_1)~groupAccessType(plus)~region(eu)"),
            visit(11, 5, "The Great Pug", "wrld_00000000-0000-4000-8000-000000000001:9~region(jp)"),
        ],
        descending: true,
        ..History::default()
    });
}

pub fn demo_messages(s: &mut State) {
    let list = templates(s);
    s.features.invites.manage = Some(Manager { list });
}

/// Choosing the message to send along.
pub fn demo_picker(s: &mut State) {
    let list = templates(s);
    s.features.invites.compose = Some(super::compose::filled(list, "Miru"));
}

/// One past visit, opened.
pub fn demo_past_details(s: &mut State) {
    demo_past_instances(s);
    let Some(history) = s.features.invites.history.as_mut() else { return };
    let visit = history.visits[0].clone();
    let start = crate::features::worlds::visit::ms(&visit.created_at);
    let minutes = |n: i64| start + n * 60_000;
    let (mut players, mut stays) = (Vec::new(), Vec::new());
    for (at, name, from, to) in [(0, "Miru", 0, 170), (1, "Kestrel", 20, 95), (2, "Oda", 60, 180)] {
        let user_id = format!("usr_00000000-0000-4000-8000-{at:012}");
        let (from_ms, to_ms) = (minutes(from), minutes(to));
        players.push(Player {
            user_id: user_id.clone(),
            name: name.to_owned(),
            visits: 1,
            joined_ms: from_ms,
            left_ms: to_ms,
            time: to_ms - from_ms,
        });
        stays.push(Stay { user_id, name: name.to_owned(), from_ms, to_ms });
    }
    history.details = Some(VisitDetails {
        world_name: visit.world_name.clone(),
        visit,
        load: Load::Ready,
        players,
        stays,
        ..VisitDetails::default()
    });
}

fn templates(s: &mut State) -> List {
    let rows = ["Come hang out!", "Join us, we are by the fireplace", "Movie night starts now"]
        .iter()
        .enumerate()
        .map(|(slot, message)| Template {
            slot: i32::try_from(slot).unwrap_or(0),
            message: (*message).to_owned(),
            updated_at: "2026-12-01T10:00:00Z".to_owned(),
        })
        .collect();
    List {
        generation: s.features.invites.next(),
        kind: MessageKind::Message,
        load: Load::Ready,
        rows,
        ..List::default()
    }
}
