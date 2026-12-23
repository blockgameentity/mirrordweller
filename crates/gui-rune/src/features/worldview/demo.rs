//! Made-up world data for the demo scenes, so the panel has rows to draw.

use serde_json::json;

use super::instance_data::Rooms;
use super::instances_model::Detail;
use super::load::{Personal, Visit};
use super::model::World;
use super::{Slice, shots, store};
use crate::entitydialog::Kind;
use crate::state::State;

use crate::store::Load;

/// The world the demo friends are in.
const PUG: &str = "wrld_00000000-0000-4000-8000-000000000001";

pub fn demo(s: &mut State) {
    let visit = |at: &str, time: i64| Visit {
        location: format!("{PUG}:12345~region(us)"),
        created_at: at.into(),
        time,
        ..Visit::default()
    };
    s.features.worldview = Slice {
        entity: PUG.into(),
        id: PUG.into(),
        load: Load::Ready,
        world: World::parse(json!({
            "id": PUG, "name": "The Great Pug", "authorName": "owlboy", "authorId": "usr_demo_author",
            "capacity": 40, "recommendedCapacity": 20, "occupants": 1240, "publicOccupants": 800,
            "privateOccupants": 440, "visits": 9_000_000, "favorites": 310_000, "heat": 7,
            "popularity": 9, "releaseStatus": "public", "version": 12,
            "description": "A cosy pub to meet people in. Darts, a fireplace and a rooftop.",
            "created_at": "2025-03-01T10:00:00Z", "updated_at": "2026-11-20T18:30:00Z",
            "storeId": "store_demo",
            "urlList": ["youtube.com", "vimeo.com"],
            "tags": ["system_approved",
 "author_tag_chill", "content_horror", "feature_emoji_disabled"],
            "unityPackages": [{"platform": "standalonewindows"}, {"platform": "android"}],
            "instances": [
                ["12345~region(us)", 18, {"eng": 1.0}],
                ["222~group(grp_demo)~groupAccessType(public)~region(eu)", 40],
                ["987~region(jp)", 6, {"jpn": 1.0}],
            ],
        })),
        personal: Personal {
            visits: vec![visit("2026-12-20T21:00:00Z", 5_400_000), visit("2026-12-02T19:15:00Z", 900_000)],
            friend_count: 4,
            ..Personal::default()
        },
        rooms: rooms(),
        store: store::Store {
            load: Load::Ready,
            listings: vec![
                json!({"listingId": "prod_demo_1", "displayName": "Golden Dart Set", "priceTokens": 450,
                    "vrcPlusDiscountPrice": 400, "listingType": "permanent",
                    "description": "Darts that gleam when you throw them."}),
                json!({"listingId": "prod_demo_2", "displayName": "Rooftop Pass", "priceTokens": 120,
                    "duration": 1, "durationType": "month", "listingType": "subscription",
                    "description": "Access to the private rooftop lounge."}),
            ],
            owned: ["prod_demo_1".to_owned()].into(),
        },
        shots: shots::demo(),
        ..Slice::default()
    };
}

fn rooms() -> Rooms {
    let pairs = |list: &[(&str, &str)]| list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
    let room = format!("{PUG}:12345~region(us)");
    Rooms {
        details: [(
            room,
            Detail { raw: json!({"ownerId": "usr_demo_creator", "n_users": 18, "categoryId": "social",
                "vibeIds": ["chill"], "platforms": {"standalonewindows": 12, "android": 6}}) },
        )]
        .into(),
        creators: [("usr_demo_creator".to_owned(), "Wandering Fox".to_owned())].into(),
        categories: pairs(&[("social", "Hangout"), ("games", "Games"), ("music", "Music")]),
        vibes: pairs(&[("chill", "Chill"), ("lively", "Lively")]),
        translated: [("social".to_owned(), ("Hangout".to_owned(), "Meet and talk".to_owned()))].into(),
        ..Rooms::default()
    }
}

/// Shows the demo world in the panel.
pub fn demo_open(s: &mut State) {
    // The friends' room, so it has the made-up details and creator.
    let room = super::instance_data::listed(s).into_iter().find(|row| !row.friends.is_empty());
    let rooms = &mut s.features.worldview.rooms;
    if let (Some(room), Some((_, detail))) = (room, rooms.details.pop_first()) {
        rooms.details.insert(room.location, detail);
    }
    s.dialog.open(Kind::World, PUG, "The Great Pug");
    s.side_panel_open = true;
}

