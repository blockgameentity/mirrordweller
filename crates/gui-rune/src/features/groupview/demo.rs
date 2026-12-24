//! A made-up group, filled in, for looking at the pages offline.

use chrono::{Duration, Utc};
use serde_json::{Value, json};

use super::visits::Visit;
use super::Slice;
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::{Load, Place, Presence};

const GROUP: &str = "grp_00000000-0000-4000-8000-000000000001";
const OWNER: &str = "usr_00000000-0000-4000-8000-0000000000aa";

fn instance(world: u32, number: u32) -> String {
    format!("wrld_00000000-0000-4000-8000-00000000000{world}:{number}~group({GROUP})~groupAccessType(members)~region(eu)")
}

/// Puts the named friends into `location`.
fn gather(s: &mut State, location: &str, names: &[&str]) {
    for friend in s.store.roster.friends.values_mut() {
        if names.contains(&friend.name.as_str()) {
            friend.presence = Presence::InGame(Place::Instance(location.to_owned()));
        }
    }
    s.store.roster.touch();
}

fn friend_id(s: &State, name: &str) -> String {
    let found = s.store.roster.friends.values().find(|friend| friend.name == name);
    found.map_or_else(String::new, |friend| friend.id.clone())
}

fn member(id: &str, name: &str, roles: &[&str]) -> Value {
    json!({ "userId": id, "roleIds": roles, "user": { "displayName": name }, "isRepresenting": roles.len() > 1 })
}

fn profile() -> Value {
    json!({
        "id": GROUP,
        "name": "Night Owls Music Club",
        "shortCode": "OWLS",
        "discriminator": "0420",
        "privacy": "default",
        "joinState": "request",
        "memberCount": 248,
        "onlineMemberCount": 31,
        "ownerId": OWNER,
        "isVerified": true,
        "storeId": "sto_1",
        "bannerUrl": "https://example.com/banner.png",
        "iconUrl": "https://example.com/icon.png",
        "languages": ["eng", "deu"],
        "createdAt": "2024-03-09T18:00:00.000Z",
        "tags": ["music", "hangout"],
        "links": ["https://example.com/owls", "https://discord.gg/example"],
        "description": "  [LISTENING PARTIES]     [Every Friday]\n\n\n\nOpen decks on Sundays. Doors open at eight, and the first set starts on the hour.\nBring headphones for the listening corner.\nSchedule and sets: https://example.com/owls",
        "rules": "Be kind.\nAsk before you record.\nNo mic spam during sets.",
        "galleries": [
            { "id": "ggal_1", "name": "Friday sets", "membersOnly": false, "description": "Photos from the floor" },
            { "id": "ggal_2", "name": "Staff", "membersOnly": true, "roleIdsToView": ["grol_host"] },
        ],
        "roles": [
            { "id": "grol_owner", "name": "Group Owner", "order": 0, "isManagementRole": true, "permissions": ["*"] },
            { "id": "grol_host", "name": "Hosts", "order": 1, "isManagementRole": true, "permissions": ["group-instance-moderate", "group-members-manage"], "description": "Runs the nights" },
            { "id": "grol_dj", "name": "Resident DJs", "order": 2, "permissions": ["group-announcement-manage"], "isSelfAssignable": true },
            { "id": "grol_all", "name": "Member", "order": 9, "defaultRole": true, "permissions": [] },
        ],
        "myMember": {
            "membershipStatus": "member",
            "roleIds": ["grol_host"],
            "visibility": "visible",
            "isSubscribedToAnnouncements": true,
            "permissions": ["group-calendar-manage", "group-galleries-manage", "group-roles-manage", "group-announcement-manage"],
        },
    })
}

fn fill(s: &mut State) {
    let (pug, rooftop) = (instance(1, 41207), instance(2, 9931));
    gather(s, &pug, &["Miru", "Kestrel", "Oda"]);
    gather(s, &rooftop, &["Nim", "Tavi"]);
    let now = Utc::now();
    let at = |hours: i64| (now + Duration::hours(hours)).to_rfc3339();
    let ids: Vec<String> = ["Miru", "Kestrel", "Oda", "Nim", "Tavi"].iter().map(|name| friend_id(s, name)).collect();
    let id = |at: usize| ids.get(at).map_or("", String::as_str);

    let gv = &mut s.features.groupview;
    *gv = Slice { id: GROUP.to_owned(), generation: 1, load: Load::Ready, ..Slice::default() };
    gv.profile = profile();
    gv.owner_name = "Vesper".to_owned();
    gv.instances.rows = vec![
        json!({
            "location": pug, "userCount": 24, "ownerId": GROUP, "displayName": "41207",
            "world": { "name": "The Great Pug", "capacity": 40 },
            "users": [{ "id": "usr_stranger_1", "displayName": "Marlowe" }, { "id": "usr_stranger_2", "displayName": "Quill" }],
        }),
        json!({
            "location": rooftop, "userCount": 7, "queueSize": 2, "ownerId": OWNER,
            "ownerName": "Vesper", "world": { "name": "Midnight Rooftop", "capacity": 16 },
        }),
    ];
    gv.visits = vec![
        Visit { location: rooftop.clone(), at: (now - Duration::minutes(40)).to_rfc3339(), minutes: 22 },
        Visit { location: pug.clone(), at: (now - Duration::days(6)).to_rfc3339(), minutes: 95 },
    ];

    gv.events.load = Load::Ready;
    gv.events.following_asked = true;
    let event = |key: &str, title: &str, start: i64, text: &str| {
        json!({
            "id": key, "ownerId": GROUP, "title": title, "startsAt": at(start), "endsAt": at(start + 3),
            "category": "music", "accessType": "group", "interestedUserCount": 18,
            "platforms": ["standalonewindows", "android"], "description": text,
        })
    };
    gv.events.rows = vec![
        event("cal_1", "Friday listening party", -1, "This week: ambient and slow house."),
        event("cal_2", "Sunday open decks", 46, "Bring a set, 30 minutes each."),
        event("cal_3", "Spring photo walk", -240, "A walk through three worlds."),
    ];

    gv.posts.load = Load::Ready;
    gv.posts.rows = vec![
        json!({ "id": "not_1", "title": "New resident DJs", "text": "Welcome Nim and Tavi to the decks. First sets this Friday.", "authorId": id(0), "createdAt": at(-20), "visibility": "public" }),
        json!({ "id": "not_2", "title": "Queue for Fridays", "text": "Instances fill fast. Join by 20:00 to get a spot.", "authorId": id(1), "createdAt": at(-170), "updatedAt": at(-100), "editorId": id(0), "visibility": "group" }),
    ];

    gv.members.load = Load::Ready;
    let mut rows = vec![
        member(OWNER, "Vesper", &["grol_owner"]),
        member(id(0), "Miru", &["grol_host", "grol_dj"]),
        member(id(1), "Kestrel", &["grol_host"]),
        member(id(3), "Nim", &["grol_dj"]),
        member(id(4), "Tavi", &["grol_dj"]),
        member(id(2), "Oda", &[]),
    ];
    let others = ["Marlowe", "Quill", "Ferris", "Luma", "Sorrel", "Pax", "Indigo", "Bram"];
    rows.extend(others.iter().enumerate().map(|(n, name)| member(&format!("usr_stranger_{}", n + 1), name, &[])));
    gv.members.offset = rows.len();
    gv.members.rows = rows;

    gv.store.load = Load::Ready;
    gv.store.listings = vec![
        json!({ "listingId": "prlis_1", "displayName": "Supporter pass", "description": "A role and a badge for a month.", "priceTokens": 1200, "vrcPlusDiscountPrice": 1000, "duration": 1, "durationType": "month" }),
        json!({ "listingId": "prlis_2", "displayName": "Night Owls hoodie", "priceTokens": 450, "listingType": "permanent" }),
    ];
    gv.store.owned_listings.insert("prlis_2".to_owned());

    for (gallery, count) in [("ggal_1", 7), ("ggal_2", 2)] {
        let pictures = gv.gallery.pictures.entry(gallery.to_owned()).or_default();
        pictures.load = Load::Ready;
        pictures.rows = (0..count)
            .map(|n| json!({ "id": format!("{gallery}_{n}"), "title": format!("Set night {}", n + 1), "imageUrl": "https://example.com/p.png", "submittedByUserId": id(0) }))
            .collect();
    }
}

/// Opens the made-up group in the dock; set `ui.detail_wide` for the full page.
/// Call after [`crate::demo::fill`].
pub fn demo(s: &mut State) {
    s.dialog.open(Kind::Group, GROUP, "Night Owls Music Club");
    s.side_panel_open = true;
    fill(s);
}
