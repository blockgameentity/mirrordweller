//! Made-up groups, events and moderation rows for offline snapshots and tests.

use chrono::{Datelike, Days, Local, NaiveDate, TimeZone};
use serde_json::{Value, json};

use super::{calendar, mine, moderate};
use crate::state::State;
use crate::store::Load;

const NAMES: [&str; 6] = [
    "Midnight Dancers",
    "Photo Walkers",
    "The Quiet Readers",
    "Game Night Collective with a rather long name",
    "World Hoppers",
    "Sketch Circle",
];

const CODES: [&str; 6] = ["DANCE", "PHOTO", "QUIET", "GAMES", "HOP", "ART"];
const COUNTS: [i64; 6] = [420, 87, 12, 1530, 260, 44];
const SEEN: [&str; 6] = ["visible", "visible", "friends", "hidden", "visible", "visible"];

fn id(index: usize) -> String {
    format!("grp_00000000-0000-4000-8000-{index:012}")
}

fn user(index: usize) -> String {
    format!("usr_00000000-0000-4000-8000-{index:012}")
}

fn group(index: usize, owner: &str) -> Value {
    json!({
        "groupId": id(index),
        "name": NAMES[index % NAMES.len()],
        "shortCode": CODES[index % 6],
        "discriminator": "1234",
        "ownerId": owner,
        "memberCount": COUNTS[index % 6],
        "memberVisibility": SEEN[index % 6],
        "isRepresenting": index == 1,
    })
}

fn rows(range: std::ops::Range<usize>, me: &str) -> Vec<mine::GroupRow> {
    range
        .filter_map(|index| mine::GroupRow::of(&group(index, if index == 0 { me } else { "usr_other" })))
        .collect()
}

/// Enough invitations for the section to fold.
fn invitations() -> Vec<mine::GroupRow> {
    let names = ["Night Market", "Cozy Campfire", "Speedrun Society", "Language Exchange", "Sunset Sailors", "Retro Arcade"];
    let invited = names.iter().enumerate().filter_map(|(at, name)| {
        let mut value = group(7 + at, "usr_other");
        value["name"] = json!(name);
        value["shortCode"] = json!(format!("INV{}", at + 1));
        mine::GroupRow::of(&value)
    });
    invited.collect()
}

fn at(day: NaiveDate, hour: u32, minute: u32) -> String {
    let naive = day.and_hms_opt(hour, minute, 0).unwrap_or_default();
    Local.from_local_datetime(&naive).earliest().map_or_else(String::new, |it| it.to_rfc3339())
}

fn event(index: usize, group: usize, title: &str, day: NaiveDate, hour: u32, hours: u32) -> Value {
    json!({
        "id": format!("cal_{index}"),
        "ownerId": id(group),
        "title": title,
        "description": "Bring a friend. Doors open ten minutes early and the playlist is shared.",
        "startsAt": at(day, hour, 0),
        "endsAt": at(day, (hour + hours).min(23), 30),
        "accessType": if index.is_multiple_of(2) { "public" } else { "group" },
        "category": "hangout",
        "interestedUserCount": 12 + index,
    })
}

fn events() -> Vec<Value> {
    let today = Local::now().date_naive();
    let near = |days: u64| {
        let ahead = today.checked_add_days(Days::new(days)).filter(|it| it.month() == today.month());
        ahead.or_else(|| today.checked_sub_days(Days::new(days))).unwrap_or(today)
    };
    vec![
        event(1, 0, "Friday floor", today, 19, 3),
        event(2, 1, "Golden hour photo walk", today, 17, 1),
        event(3, 3, "Cancelled: trivia night", today, 20, 2),
        event(4, 4, "Portal roulette", today, 19, 1),
        event(5, 5, "Figure sketching", near(1), 18, 2),
        event(6, 0, "Friday floor", near(7), 19, 3),
        event(7, 2, "Silent reading", near(2), 10, 2),
    ]
}

fn calendar_data(s: &mut State) {
    let me = s.store.me().to_owned();
    let calendar = &mut s.features.groups.calendar;
    calendar.owner = me;
    calendar.events = events();
    calendar.load = Load::Ready;
    calendar.following = ["cal_1".to_owned(), "cal_5".to_owned()].into();
    calendar.names = (0..NAMES.len()).map(|index| (id(index), NAMES[index].to_owned())).collect();
    calendar.discover = calendar::Discover {
        events: events().into_iter().take(4).collect(),
        cursor: "more".to_owned(),
        load: Load::Ready,
        ..Default::default()
    };
}

fn profile(me: &str) -> Value {
    json!({
        "name": NAMES[0],
        "memberCount": 420,
        "onlineMemberCount": 37,
        "ownerId": me,
        "myMember": { "permissions": ["*"], "roleIds": [] },
        "roles": [
            { "id": "grol_host", "name": "Host" },
            { "id": "grol_dj", "name": "DJ" },
        ],
    })
}

fn member(index: usize, name: &str) -> Value {
    json!({
        "userId": user(index),
        "user": { "displayName": name },
        "roleIds": if index.is_multiple_of(3) { vec!["grol_host", "grol_dj"] } else { vec![] },
        "managerNotes": if index % 4 == 1 { "Helps with the sound desk." } else { "" },
        "membershipStatus": "member",
        "joinedAt": format!("2026-{:02}-14T18:30:00Z", 1 + index % 11),
    })
}

fn moderation(s: &mut State) {
    let me = s.store.me().to_owned();
    let desk = &mut s.features.groups.moderate;
    desk.owner = me.clone();
    desk.groups_load = Load::Ready;
    desk.groups = [0, 1, 3]
        .map(|index| moderate::ModGroup {
            id: id(index),
            name: NAMES[index].to_owned(),
            icon_url: String::new(),
            member_count: group(index, "")["memberCount"].as_i64(),
        })
        .to_vec();
    desk.group_id = id(0);
    desk.profile = profile(&me);
    desk.profile_load = Load::Ready;
    let names = ["Miru", "Kestrel", "Oda", "Nim", "Tavi", "Juno", "Sable", "Wren", "Basil", "Io"];
    let members: Vec<Value> =
        names.iter().enumerate().map(|(index, name)| member(index, name)).collect();
    for tab in moderate::Tab::ALL {
        let table = &mut desk.tables[tab as usize];
        table.load = Load::Ready;
        table.rows = members.clone();
    }
    desk.tables[0].selected = [user(1), user(3)].into();
    desk.members.has_more = true;
    desk.logs.load = Load::Ready;
    desk.logs.types = vec!["group.member.role.assign".to_owned(), "group.update".to_owned()];
    desk.logs.rows = (0..8)
        .map(|index| {
            json!({
                "id": format!("gaud_{index}"),
                "created_at": format!("2026-12-{:02}T20:00:00Z", 20 - index),
                "eventType": desk.logs.types[index % 2],
                "actorId": user(index),
                "actorDisplayName": names[index],
                "description": format!("{} updated the group.", names[index]),
                "data": { "name": { "old": "Dancers", "new": "Midnight Dancers" } },
                "targetId": if index == 1 { "wrld_00000000-0000-4000-8000-000000000001" } else { "" },
            })
        })
        .collect();
}

/// Fills the pages for the signed-in demo account.
pub fn demo(s: &mut State) {
    let me = s.store.me().to_owned();
    let list = &mut s.features.groups.mine;
    list.owner = me.clone();
    list.load = Load::Ready;
    list.groups = rows(0..6, &me);
    list.invited = invitations();
    list.instances = vec![mine::Room {
        group_id: id(0),
        location: "wrld_00000000-0000-4000-8000-000000000001:4242~group(grp_x)".to_owned(),
        world: "The Great Pug".to_owned(),
        people: 18,
    }];
    calendar_data(s);
    moderation(s);
}

/// A filled My Reports list.
fn reports(s: &mut State) {
    let report = |index: usize, kind: &str, name: &str, reason: &str, description: &str| {
        json!({
            "id": format!("mrpt_{index}"),
            "type": kind,
            "contentId": format!("{kind}_{index}"),
            "contentName": name,
            "reason": reason,
            "description": description,
            "created": format!("2026-12-{:02}T19:{:02}:00Z", 21 - index * 3, 10 + index),
        })
    };
    let list = &mut s.features.groups.reports;
    list.rows = vec![
        report(0, "user", "Loud Stranger", "harassment", "Followed me across three worlds and kept shouting."),
        report(1, "world", "Totally Normal Room", "inappropriate", "The poster on the back wall."),
        report(2, "avatar", "Flashbang Fox", "flashing", "Full-screen strobe on a gesture."),
        report(3, "group", "Free Credits Club", "spam", "Invites everyone in the instance to a scam link."),
        report(4, "user", "A display name long enough to need cutting off in this list", "hacking", ""),
    ];
    list.has_next = true;
    list.load = Load::Ready;
}

/// The groups pages' own scenes, over the filled demo.
pub fn scene(s: &mut State, name: &str) {
    match name {
        "calendar" | "timeline" => {
            s.features.groups.on_calendar = true;
            if name == "timeline" {
                s.features.groups.calendar.view = calendar::View::Timeline;
            }
        }
        "moderation-logs" => s.features.groups.moderate.tab = moderate::Tab::Logs,
        "reports" => {
            reports(s);
            s.ui.open = Some(moderate::reports::DIALOG.to_owned());
        }
        _ => {}
    }
}
