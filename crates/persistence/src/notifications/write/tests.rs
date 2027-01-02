use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use vrcx_0_store_fjall::{
    NotificationQuery, NotificationRecord, NotificationVersion, NotificationsRepo,
};

use crate::database::DatabaseService;

use super::*;

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vrcx-0-notification-write-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn test_db(name: &str) -> Result<(TestDir, DatabaseService), Error> {
    let dir = TestDir::new(name);
    let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3"))?;
    Ok((dir, db))
}

fn get_record(
    db: &DatabaseService,
    owner: &str,
    id: &str,
) -> Result<Option<NotificationRecord>, Error> {
    db.with_store(|store| Ok(NotificationsRepo::new(store).get(owner, id)?))
}

fn query_records(
    db: &DatabaseService,
    owner: &str,
    version: Option<NotificationVersion>,
) -> Result<Vec<NotificationRecord>, Error> {
    db.with_store(|store| {
        let mut rows = NotificationsRepo::new(store).query(
            owner,
            &NotificationQuery {
                version,
                ..NotificationQuery::default()
            },
        )?;
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(rows)
    })
}

#[test]
fn notification_add_v1_maps_legacy_fields_and_preserves_the_first_insert() -> Result<(), Error> {
    let (_dir, db) = test_db("v1-insert")?;

    notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": " notif_v1 ",
            "createdAt": "2026-05-15T00:00:00Z",
            "type": "invite",
            "senderUserId": "usr_sender",
            "senderUsername": "Sender",
            "receiverUserId": "usr_self",
            "message": "Join me",
            "imageUrl": "https://images.example/fallback.png",
            "$isExpired": true,
            "details": {
                "worldId": "wrld_invite",
                "worldName": "Invite World",
                "imageUrl": "https://images.example/details.png",
                "inviteMessage": "Invite text",
                "requestMessage": "Request text",
                "responseMessage": "Response text"
            }
        }),
    )?;
    notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": "notif_v1",
            "created_at": "2026-05-16T00:00:00Z",
            "type": "friendRequest",
            "message": "Replacement must be ignored"
        }),
    )?;
    notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": "notif_fallback",
            "created_at": "2026-05-16T00:01:00Z",
            "type": "invite",
            "imageUrl": "https://images.example/fallback.png"
        }),
    )?;

    let rec = get_record(&db, "usr_self", "notif_v1")?.unwrap();
    assert_eq!(rec.created_at, "2026-05-15T00:00:00Z");
    assert_eq!(rec.notification_type, "invite");
    assert_eq!(rec.sender_user_id, "usr_sender");
    assert_eq!(rec.sender_username, "Sender");
    assert_eq!(rec.receiver_user_id, "usr_self");
    assert_eq!(rec.message, "Join me");
    assert_eq!(rec.world_id, "wrld_invite");
    assert_eq!(rec.world_name, "Invite World");
    assert_eq!(rec.image_url, "https://images.example/details.png");
    assert_eq!(rec.invite_message, "Invite text");
    assert_eq!(rec.request_message, "Request text");
    assert_eq!(rec.response_message, "Response text");
    assert!(rec.expired);
    assert!(rec.seen);

    let fallback = get_record(&db, "usr_self", "notif_fallback")?.unwrap();
    assert_eq!(fallback.image_url, "https://images.example/fallback.png");

    let error = notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": "missing_type",
            "created_at": "2026-05-15T00:00:00Z"
        }),
    )
    .unwrap_err();
    assert!(matches!(error, Error::Custom(_)));
    let blank_id_error = notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": "   ",
            "created_at": "2026-05-15T00:00:00Z",
            "type": "invite"
        }),
    )
    .unwrap_err();
    assert!(matches!(blank_id_error, Error::Custom(_)));
    Ok(())
}

#[test]
fn friend_request_sync_reconciles_complete_remote_lists_and_revives_current_rows(
) -> Result<(), Error> {
    let (_dir, db) = test_db("friend-request-sync")?;
    for (id, type_name) in [
        ("stale-visible", "friendRequest"),
        ("current-visible", "friendRequest"),
        ("stale-hidden", "ignoredFriendRequest"),
    ] {
        notification_add_v1(
            &db,
            "usr_self".into(),
            json!({
                "id": id,
                "createdAt": "2026-05-15T00:00:00Z",
                "type": type_name,
                "message": "stale",
                "$isExpired": true
            }),
        )?;
    }

    notification_friend_requests_sync(
        &db,
        "usr_self".into(),
        vec![json!({
            "id": "current-visible",
            "createdAt": "2026-05-16T00:00:00Z",
            "type": "friendRequest",
            "message": "current"
        })],
        true,
        vec![json!({
            "id": "current-hidden",
            "createdAt": "2026-05-17T00:00:00Z",
            "type": "ignoredFriendRequest",
            "message": "hidden"
        })],
        true,
    )?;

    let rows: Vec<_> = query_records(&db, "usr_self", Some(NotificationVersion::V1))?
        .into_iter()
        .filter(|r| {
            matches!(
                r.notification_type.as_str(),
                "friendRequest" | "ignoredFriendRequest"
            )
        })
        .map(|r| (r.id, r.notification_type, r.message, r.expired))
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                "current-hidden".into(),
                "ignoredFriendRequest".into(),
                "hidden".into(),
                false
            ),
            (
                "current-visible".into(),
                "friendRequest".into(),
                "current".into(),
                false
            ),
            (
                "stale-hidden".into(),
                "ignoredFriendRequest".into(),
                "stale".into(),
                true
            ),
            (
                "stale-visible".into(),
                "friendRequest".into(),
                "stale".into(),
                true
            ),
        ]
    );
    Ok(())
}

#[test]
fn friend_request_sync_keeps_missing_rows_when_remote_pages_are_truncated() -> Result<(), Error> {
    let (_dir, db) = test_db("friend-request-sync-truncated")?;
    notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": "possibly-unfetched",
            "createdAt": "2026-05-15T00:00:00Z",
            "type": "friendRequest"
        }),
    )?;

    notification_friend_requests_sync(
        &db,
        "usr_self".into(),
        Vec::new(),
        false,
        Vec::new(),
        false,
    )?;

    let rec = get_record(&db, "usr_self", "possibly-unfetched")?.unwrap();
    assert!(!rec.expired);
    Ok(())
}

#[test]
fn notification_add_v2_accepts_aliases_defaults_json_and_replaces_existing_rows(
) -> Result<(), Error> {
    let (_dir, db) = test_db("v2-replace")?;

    notification_add_v2(
        &db,
        "usr_self".into(),
        json!({
            "id": " notif_v2 ",
            "createdAt": "2026-05-15T00:01:00Z",
            "updatedAt": "2026-05-15T00:02:00Z",
            "expiresAt": "2026-05-16T00:01:00Z",
            "type": "friendRequest",
            "link": "https://vrchat.com/home/user/usr_sender",
            "linkText": "Open user",
            "message": "Add me",
            "title": "Friend request",
            "imageUrl": "https://images.example/v2.png",
            "seen": true,
            "senderUserId": "usr_sender",
            "senderUsername": "Sender",
            "data": { "groupName": "Group Alpha" },
            "responses": [{ "type": "accept" }],
            "details": { "worldId": "wrld_v2" }
        }),
    )?;
    notification_add_v2(
        &db,
        "usr_self".into(),
        json!({
            "id": "notif_v2",
            "created_at": "2026-05-17T00:01:00Z",
            "updated_at": "2026-05-17T00:02:00Z",
            "expires_at": "2026-05-18T00:01:00Z",
            "type": "invite",
            "link_text": "Open world",
            "message": "Replacement",
            "image_url": "https://images.example/replacement.png",
            "sender_user_id": "usr_replacement",
            "sender_username": "Replacement Sender"
        }),
    )?;

    let rec = get_record(&db, "usr_self", "notif_v2")?.unwrap();
    assert_eq!(rec.created_at, "2026-05-17T00:01:00Z");
    assert_eq!(rec.updated_at, "2026-05-17T00:02:00Z");
    assert_eq!(rec.expires_at, "2026-05-18T00:01:00Z");
    assert_eq!(rec.notification_type, "invite");
    assert_eq!(rec.link, "");
    assert_eq!(rec.link_text, "Open world");
    assert_eq!(rec.message, "Replacement");
    assert_eq!(rec.title, "");
    assert_eq!(rec.image_url, "https://images.example/replacement.png");
    assert!(rec.seen);
    assert_eq!(rec.sender_user_id, "usr_replacement");
    assert_eq!(rec.sender_username, "Replacement Sender");
    assert_eq!(serde_json::from_str::<Value>(&rec.data_json)?, json!({}));
    assert_eq!(
        serde_json::from_str::<Value>(&rec.responses_json)?,
        json!([])
    );
    assert_eq!(serde_json::from_str::<Value>(&rec.details_json)?, json!({}));

    let v2 = query_records(&db, "usr_self", Some(NotificationVersion::V2))?;
    assert_eq!(v2.len(), 1);

    notification_add_v2(&db, "usr_self".into(), json!({ "id": "   " }))?;
    let v2_after = query_records(&db, "usr_self", Some(NotificationVersion::V2))?;
    assert_eq!(v2_after.len(), 1);
    Ok(())
}

#[test]
fn notification_mutations_update_only_the_requested_rows() -> Result<(), Error> {
    let (_dir, db) = test_db("mutations")?;
    for id in ["first", "second", "third"] {
        notification_add_v2(
            &db,
            "usr_self".into(),
            json!({
                "id": id,
                "createdAt": "2026-05-15T00:01:00Z",
                "seen": false
            }),
        )?;
    }
    notification_add_v1(
        &db,
        "usr_self".into(),
        json!({
            "id": "legacy",
            "created_at": "2026-05-15T00:00:00Z",
            "type": "invite",
            "$isExpired": true
        }),
    )?;

    notification_v2_mark_seen(&db, "usr_self".into(), " first ".into())?;
    notification_mark_read_bulk(
        &db,
        "usr_self".into(),
        [" second ", "", "missing"]
            .into_iter()
            .map(|id| NotificationRead {
                id: id.into(),
                version: 2,
                expire: false,
            })
            .collect(),
    )?;
    let before = Utc::now();
    notification_v2_expire(&db, "usr_self".into(), " third ".into())?;
    let after = Utc::now();
    notification_update_expired(&db, "usr_self".into(), " legacy ".into(), false)?;

    let v2 = query_records(&db, "usr_self", Some(NotificationVersion::V2))?;
    assert_eq!(v2[0].id, "first");
    assert_eq!(v2[0].expires_at, "");
    assert!(v2[0].seen);
    assert_eq!(v2[1].id, "second");
    assert_eq!(v2[1].expires_at, "");
    assert!(v2[1].seen);
    assert_eq!(v2[2].id, "third");
    assert!(v2[2].seen);
    let expires_at = DateTime::parse_from_rfc3339(&v2[2].expires_at)
        .unwrap()
        .with_timezone(&Utc);
    assert!(expires_at.timestamp_millis() >= before.timestamp_millis());
    assert!(expires_at.timestamp_millis() <= after.timestamp_millis());

    let legacy = get_record(&db, "usr_self", "legacy")?.unwrap();
    assert!(!legacy.expired);
    Ok(())
}

#[test]
fn expiring_a_v1_notification_marks_it_seen() -> Result<(), Error> {
    let (_dir, db) = test_db("notification-v1-expired-seen")?;
    for id in ["flagged", "expired"] {
        notification_add_v1(
            &db,
            "usr_self".into(),
            json!({
                "id": id,
                "created_at": "2026-05-15T00:00:00Z",
                "type": "friendRequest"
            }),
        )?;
    }

    notification_update_expired(&db, "usr_self".into(), "flagged".into(), true)?;
    notification_expire(&db, "usr_self".into(), "expired".into())?;

    for id in ["flagged", "expired"] {
        let row = get_record(&db, "usr_self", id)?.unwrap();
        assert!(row.expired, "{id}");
        assert!(row.seen, "{id}");
    }
    Ok(())
}

#[test]
fn mark_read_bulk_marks_seen_or_expires_per_version() -> Result<(), Error> {
    let (_dir, db) = test_db("mark-read-bulk")?;
    for (id, notification_type) in [("legacy", "friendRequest"), ("invite", "invite")] {
        notification_add_v1(
            &db,
            "usr_self".into(),
            json!({
                "id": id,
                "created_at": "2026-05-15T00:00:00Z",
                "type": notification_type
            }),
        )?;
    }
    notification_add_v2(
        &db,
        "usr_self".into(),
        json!({
            "id": "modern",
            "createdAt": "2026-05-15T00:01:00Z",
            "seen": false
        }),
    )?;

    notification_mark_read_bulk(
        &db,
        "usr_self".into(),
        vec![
            NotificationRead {
                id: "legacy".into(),
                version: 1,
                expire: false,
            },
            NotificationRead {
                id: "invite".into(),
                version: 1,
                expire: true,
            },
            NotificationRead {
                id: "modern".into(),
                version: 2,
                expire: false,
            },
        ],
    )?;

    let legacy = get_record(&db, "usr_self", "legacy")?.unwrap();
    let invite = get_record(&db, "usr_self", "invite")?.unwrap();
    let modern = get_record(&db, "usr_self", "modern")?.unwrap();
    assert!(!legacy.expired && legacy.seen);
    assert!(invite.expired && invite.seen);
    assert!(modern.seen && modern.expires_at.is_empty());
    Ok(())
}

#[test]
fn combined_expire_and_delete_do_not_cross_accounts() -> Result<(), Error> {
    let (_dir, db) = test_db("combined-actions")?;
    notification_add_v2(
        &db,
        "usr_self".into(),
        json!({
            "id": "shared",
            "createdAt": "2026-05-15T00:01:00Z",
            "type": "invite",
            "message": "Own"
        }),
    )?;
    notification_add_v2(
        &db,
        "usr_other".into(),
        json!({
            "id": "shared",
            "createdAt": "2026-05-15T00:01:00Z",
            "type": "invite",
            "message": "Other"
        }),
    )?;

    let before = Utc::now();
    notification_expire(&db, "usr_self".into(), " shared ".into())?;
    let after = Utc::now();

    let own = get_record(&db, "usr_self", "shared")?.unwrap();
    assert!(own.seen);
    let expires_at = DateTime::parse_from_rfc3339(&own.expires_at)
        .unwrap()
        .with_timezone(&Utc);
    assert!(expires_at.timestamp_millis() >= before.timestamp_millis());
    assert!(expires_at.timestamp_millis() <= after.timestamp_millis());

    let other = get_record(&db, "usr_other", "shared")?.unwrap();
    assert!(other.expires_at.is_empty());
    assert!(!other.seen);

    notification_delete(&db, "usr_self".into(), " shared ".into())?;
    assert!(get_record(&db, "usr_self", "shared")?.is_none());
    assert!(get_record(&db, "usr_other", "shared")?.is_some());
    Ok(())
}

#[test]
fn notification_v2_upsert_does_not_make_seen_rows_unseen() -> Result<(), Error> {
    let (_dir, db) = test_db("notification-v2-seen-monotonic")?;
    let notification = |seen| {
        json!({
            "id": "notif_seen",
            "createdAt": "2026-07-22T00:00:00Z",
            "type": "inviteResponse",
            "seen": seen
        })
    };

    notification_add_v2(&db, "usr_self".into(), notification(true))?;
    notification_add_v2(&db, "usr_self".into(), notification(false))?;

    let rec = get_record(&db, "usr_self", "notif_seen")?.unwrap();
    assert!(rec.seen);
    Ok(())
}
