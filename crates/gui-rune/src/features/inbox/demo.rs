//! Made-up notifications for offline snapshots and the page tests.

use serde_json::{Value, json};

use crate::state::State;
use crate::store::Load;

use super::load;

const PUG: &str = "wrld_00000000-0000-4000-8000-000000000001:12345~hidden(usr_00000000-0000-4000-8000-000000000000)~region(use)";

fn note(id: &str, kind: &str, minutes: i64, sender: (usize, &str), extra: Value) -> Value {
    let at = chrono::Utc::now() - chrono::Duration::minutes(minutes);
    let mut row = json!({
        "id": id, "type": kind, "version": 1, "createdAt": at.to_rfc3339(), "seen": false,
        "senderUserId": format!("usr_00000000-0000-4000-8000-{:012}", sender.0),
        "senderUsername": sender.1, "responses": [], "details": {},
    });
    if let (Some(row), Some(extra)) = (row.as_object_mut(), extra.as_object()) {
        row.extend(extra.clone());
    }
    row
}

pub fn demo(s: &mut State) {
    let later = (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339();
    let pug = json!({ "worldId": PUG, "worldName": "The Great Pug" });
    let mine = "wrld_00000000-0000-4000-8000-000000000002:5~private(usr_00000000-0000-4000-8000-0000000000ff)";
    // Somewhere to invite people to.
    if let Some(session) = s.store.session.as_mut() {
        if !session.user.is_object() {
            session.user = json!({});
        }
        session.user["location"] = mine.into();
        session.user["$locationTag"] = mine.into();
    }
    let rows = vec![
        note("demo-invite", "invite", 4, (0, "Miru"), json!({
            "expiresAt": later,
            "details": { "worldId": PUG, "worldName": "The Great Pug",
                "inviteMessage": "Come hang out, we are by the fireplace" },
        })),
        note("demo-request", "requestInvite", 9, (3, "Nim"), json!({
            "details": { "requestMessage": "Can I join you?" },
        })),
        note("demo-friend", "friendRequest", 31, (4, "Tavi"), json!({})),
        note("demo-announce", "group.announcement", 55, (90, "Night Owls"), json!({
            "version": 2, "senderUserId": "grp_00000000-0000-4000-8000-000000000001",
            "data": { "groupName": "Night Owls", "announcementTitle": "Friday movie night",
                "announcementDescription": "Doors open at nine." },
            "message": "Doors open at nine. Bring a friend and a blanket, we start on time.",
        })),
        note("demo-group-invite", "group.invite", 80, (2, "Oda"), json!({
            "version": 2,
            "data": { "groupName": "Night Owls", "managerUserDisplayName": "Oda",
                "groupId": "grp_00000000-0000-4000-8000-000000000001" },
            "message": "Oda invited you to join Night Owls",
            "responses": [{ "type": "accept", "data": "", "text": "Accept", "icon": "check" },
                { "type": "delete", "data": "", "text": "Decline", "icon": "cancel" }],
        })),
        note("demo-boop", "boop", 130, (8, "Wren"), json!({
            "version": 2, "seen": true, "details": { "emojiId": "default_hand_wave" },
        })),
        note("demo-closed", "instance.closed", 150, (0, ""), json!({
            "version": 2, "seen": true, "senderUserId": "", "data": { "worldId": PUG },
            "expiresAt": "2020-01-01T00:00:00Z",
        })),
        note("demo-response", "inviteResponse", 60 * 27, (1, "Kestrel"), json!({
            "seen": true, "details": { "responseMessage": "Sorry, heading to bed" },
        })),
        note("demo-old", "requestInviteResponse", 60 * 50, (9, "Basil"), json!({
            "seen": true, "details": { "responseMessage": "Not right now" },
        })),
        note("demo-old-invite", "invite", 60 * 51, (10, "Io"), json!({
            "seen": true, "expired": true, "details": pug,
        })),
    ];
    s.features.inbox.user = s.store.me().to_owned();
    s.features.inbox.rows = super::store::merge_loaded(rows, &[]);
    s.features.inbox.load = Load::Ready;
    load::recount(s);
    s.features.inbox.new_here.clear();
}

/// The list with rows held back while scrolled, and "mark all" half done.
pub fn demo_busy(s: &mut State) {
    s.features.inbox.held.extend(["demo-friend".to_owned(), "demo-boop".to_owned()]);
    s.features.inbox.progress = Some((2, 6));
}

/// A notification's picture, looked at.
pub fn demo_picture(s: &mut State) {
    let url = "https://example.invalid/poster.png".to_owned();
    s.features.inbox.preview = Some(("Friday movie night".to_owned(), url, None));
}
