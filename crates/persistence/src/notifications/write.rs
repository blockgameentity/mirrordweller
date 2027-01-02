use serde_json::Value;
use vrcx_0_contracts::notifications::AppNotification;
use vrcx_0_contracts::realtime::{NotificationExpiration, NotificationV2Update};
use vrcx_0_core::json::JsonExt;
use vrcx_0_core::text::first_non_empty;
use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::{
    FjallStore, NotificationQuery, NotificationRecord, NotificationVersion, NotificationsRepo,
    WriteBatch,
};

use crate::common::{
    bool_field, json_string, normalize_text, now_iso, object_field, object_field_bool,
    object_field_json, object_field_optional_string, object_field_string,
};
use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

fn opt_str_or_empty(value: &Value, keys: &[&str]) -> String {
    object_field_optional_string(value, keys)
        .as_str()
        .map(str::to_owned)
        .unwrap_or_default()
}

fn build_v1_record(notification: &Value, force_active: bool) -> Result<NotificationRecord, Error> {
    let id = normalize_text(object_field_string(notification, &["id"]));
    let created_at = object_field_string(notification, &["created_at", "createdAt"]);
    let notification_type = object_field_string(notification, &["type"]);
    if id.is_empty() || created_at.is_empty() || notification_type.is_empty() {
        return Err(Error::Custom(
            "Notification is missing required field".into(),
        ));
    }

    let details = object_field(notification, "details").unwrap_or(&Value::Null);
    let image_url = object_field_string(notification, &["imageUrl"]);
    let detail_image_url = object_field_string(details, &["imageUrl"]);
    let expired = !force_active && object_field_bool(notification, "$isExpired");
    let seen = object_field_bool(notification, "seen") || expired;
    let created_at_ms = parse_iso_to_ms(&created_at);

    Ok(NotificationRecord {
        id,
        version: Some(NotificationVersion::V1),
        seq: 0,
        created_at,
        created_at_ms,
        notification_type,
        sender_user_id: object_field_string(notification, &["senderUserId"]),
        sender_username: object_field_string(notification, &["senderUsername"]),
        receiver_user_id: object_field_string(notification, &["receiverUserId"]),
        message: object_field_string(notification, &["message"]),
        world_id: object_field_string(details, &["worldId"]),
        world_name: object_field_string(details, &["worldName"]),
        image_url: if detail_image_url.is_empty() {
            image_url
        } else {
            detail_image_url
        },
        invite_message: object_field_string(details, &["inviteMessage"]),
        request_message: object_field_string(details, &["requestMessage"]),
        response_message: object_field_string(details, &["responseMessage"]),
        location: object_field_string(notification, &["location"]),
        expired,
        seen,
        ..NotificationRecord::default()
    })
}

fn write_v1_record(
    store: &FjallStore,
    owner: &str,
    mut record: NotificationRecord,
    replace: bool,
) -> Result<(), Error> {
    let repo = NotificationsRepo::new(store);
    if let Some(existing) = repo.get(owner, &record.id)? {
        if !replace {
            return Ok(());
        }
        record.seen = record.seen || existing.seen;
    }
    repo.upsert(owner, record)?;
    Ok(())
}

pub fn notification_add_v1(
    db: &DatabaseService,
    user_id: String,
    notification: Value,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let record = build_v1_record(&notification, false)?;
    db.with_store(|store| write_v1_record(store, &owner, record, false))
}

pub fn notification_friend_requests_sync(
    db: &DatabaseService,
    user_id: String,
    visible: Vec<Value>,
    visible_complete: bool,
    hidden: Vec<Value>,
    hidden_complete: bool,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let visible = visible
        .iter()
        .map(|n| build_v1_record(n, true))
        .collect::<Result<Vec<_>, _>>()?;
    let hidden = hidden
        .iter()
        .map(|n| build_v1_record(n, true))
        .collect::<Result<Vec<_>, _>>()?;

    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        let mut expire_types = Vec::new();
        if visible_complete {
            expire_types.push("friendRequest".to_string());
        }
        if hidden_complete {
            expire_types.push("ignoredFriendRequest".to_string());
        }
        if !expire_types.is_empty() {
            let existing = repo.query(
                &owner,
                &NotificationQuery {
                    types: expire_types,
                    version: Some(NotificationVersion::V1),
                    limit: usize::MAX,
                    ..NotificationQuery::default()
                },
            )?;
            for mut rec in existing {
                if !rec.expired {
                    rec.expired = true;
                    repo.upsert(&owner, rec)?;
                }
            }
        }
        for record in visible.into_iter().chain(hidden) {
            write_v1_record(store, &owner, record, true)?;
        }
        Ok(())
    })
}

pub fn notification_add_v2(
    db: &DatabaseService,
    user_id: String,
    notification: Value,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let id = normalize_text(object_field_string(&notification, &["id"]));
    if id.is_empty() {
        return Ok(());
    }
    let created_at = opt_str_or_empty(&notification, &["createdAt", "created_at"]);
    let created_at_ms = parse_iso_to_ms(&created_at);
    let mut record = NotificationRecord {
        id,
        version: Some(NotificationVersion::V2),
        seq: 0,
        created_at,
        created_at_ms,
        updated_at: opt_str_or_empty(&notification, &["updatedAt", "updated_at"]),
        expires_at: opt_str_or_empty(&notification, &["expiresAt", "expires_at"]),
        notification_type: opt_str_or_empty(&notification, &["type"]),
        link: opt_str_or_empty(&notification, &["link"]),
        link_text: opt_str_or_empty(&notification, &["linkText", "link_text"]),
        message: opt_str_or_empty(&notification, &["message"]),
        title: opt_str_or_empty(&notification, &["title"]),
        image_url: opt_str_or_empty(&notification, &["imageUrl", "image_url"]),
        seen: object_field_bool(&notification, "seen"),
        sender_user_id: opt_str_or_empty(&notification, &["senderUserId", "sender_user_id"]),
        sender_username: opt_str_or_empty(&notification, &["senderUsername", "sender_username"]),
        data_json: object_field_json(&notification, "data", Value::Object(Default::default())),
        responses_json: object_field_json(&notification, "responses", Value::Array(Vec::new())),
        details_json: object_field_json(
            &notification,
            "details",
            Value::Object(Default::default()),
        ),
        ..NotificationRecord::default()
    };

    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        if let Some(existing) = repo.get(&owner, &record.id)? {
            record.seen = record.seen || existing.seen;
        }
        repo.upsert(&owner, record)?;
        Ok(())
    })
}

pub fn notification_v2_expire(
    db: &DatabaseService,
    user_id: String,
    id: String,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let id = normalize_text(id);
    if id.is_empty() {
        return Ok(());
    }
    let now = now_iso();
    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        if let Some(mut rec) = repo.get(&owner, &id)? {
            if rec.effective_version() == NotificationVersion::V2 {
                rec.expires_at = now;
                rec.seen = true;
                repo.upsert(&owner, rec)?;
            }
        }
        Ok(())
    })
}

pub fn notification_v2_mark_seen(
    db: &DatabaseService,
    user_id: String,
    id: String,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let id = normalize_text(id);
    if id.is_empty() {
        return Ok(());
    }
    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        if let Some(rec) = repo.get(&owner, &id)? {
            if rec.effective_version() == NotificationVersion::V2 {
                repo.mark_seen(&owner, &id, true)?;
            }
        }
        Ok(())
    })
}

pub fn notification_update_expired(
    db: &DatabaseService,
    user_id: String,
    id: String,
    expired: bool,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let id = normalize_text(id);
    if id.is_empty() {
        return Ok(());
    }
    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        if let Some(mut rec) = repo.get(&owner, &id)? {
            if rec.effective_version() == NotificationVersion::V1 {
                rec.expired = expired;
                if expired {
                    rec.seen = true;
                }
                repo.upsert(&owner, rec)?;
            }
        }
        Ok(())
    })
}

pub fn notification_delete(db: &DatabaseService, user_id: String, id: String) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let id = normalize_text(id);
    if id.is_empty() {
        return Ok(());
    }
    db.with_store(|store| {
        NotificationsRepo::new(store).delete(&owner, &id)?;
        Ok(())
    })
}

pub fn notification_expire(db: &DatabaseService, user_id: String, id: String) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let id = normalize_text(id);
    if id.is_empty() {
        return Ok(());
    }
    let now = now_iso();
    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        if let Some(mut rec) = repo.get(&owner, &id)? {
            match rec.effective_version() {
                NotificationVersion::V1 => {
                    rec.expired = true;
                    rec.seen = true;
                    repo.upsert(&owner, rec)?;
                }
                NotificationVersion::V2 => {
                    rec.expires_at = now;
                    rec.seen = true;
                    repo.upsert(&owner, rec)?;
                }
                NotificationVersion::AppLog => {}
            }
        }
        Ok(())
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationRead {
    pub id: String,
    pub version: i64,
    pub expire: bool,
}

pub fn notification_mark_read_bulk(
    db: &DatabaseService,
    user_id: String,
    reads: Vec<NotificationRead>,
) -> Result<(), Error> {
    let owner = normalize_text(&user_id);
    normalize_user_table_prefix(&owner)?;
    let now = now_iso();
    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        for read in &reads {
            let id = normalize_text(&read.id);
            if id.is_empty() {
                continue;
            }
            if let Some(mut rec) = repo.get(&owner, &id)? {
                rec.seen = true;
                if read.expire {
                    if read.version >= 2 {
                        rec.expires_at = now.clone();
                    } else {
                        rec.expired = true;
                    }
                }
                repo.upsert(&owner, rec)?;
            }
        }
        Ok(())
    })
}

pub(crate) fn insert_app_notification(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    notification: &AppNotification,
) -> Result<u64, Error> {
    if notification.id.is_empty()
        || notification.created_at.is_empty()
        || notification.r#type.is_empty()
        || notification.message_key.is_empty()
    {
        return Err(Error::InvalidData(
            "App notification requires id, createdAt, type, and messageKey.".into(),
        ));
    }
    let repo = NotificationsRepo::new(store);
    if repo.get(owner, &notification.id)?.is_some() {
        return Ok(0);
    }
    let message_params = serde_json::to_string(&notification.message_params)
        .map_err(|error| Error::InvalidData(error.to_string()))?;
    let rec = NotificationRecord {
        id: notification.id.clone(),
        version: Some(NotificationVersion::AppLog),
        seq: store.next_live_seq()?,
        created_at: notification.created_at.clone(),
        created_at_ms: parse_iso_to_ms(&notification.created_at),
        notification_type: notification.r#type.clone(),
        subject_id: notification.subject_id.clone(),
        subject_name: notification.subject_name.clone(),
        image_url: notification.image_url.clone(),
        message_key: notification.message_key.clone(),
        message_params_json: message_params,
        seen: true,
        ..NotificationRecord::default()
    };
    repo.write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

pub(crate) fn upsert_notification_v1(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    notification: &Value,
) -> Result<u64, Error> {
    let id = notification.text_field("id");
    let created_at_snake = notification.text_field("created_at");
    let created_at_camel = notification.text_field("createdAt");
    let created_at =
        first_non_empty([created_at_snake.as_str(), created_at_camel.as_str()]).to_string();
    let notification_type = notification.text_field("type");
    if id.is_empty() || created_at.is_empty() || notification_type.is_empty() {
        return Err(Error::InvalidData(
            "Notification v1 upsert requires id, createdAt/created_at, and type.".into(),
        ));
    }
    let repo = NotificationsRepo::new(store);
    if repo.get(owner, &id)?.is_some() {
        return Ok(0);
    }
    let details = notification.get("details").unwrap_or(&Value::Null);
    let expired =
        bool_field(notification.get("$isExpired")) || bool_field(notification.get("expired"));
    let seen = bool_field(notification.get("seen")) || expired;
    let details_image = details.text_field("imageUrl");
    let notification_image = notification.text_field("imageUrl");
    let rec = NotificationRecord {
        id,
        version: Some(NotificationVersion::V1),
        seq: store.next_live_seq()?,
        created_at_ms: parse_iso_to_ms(&created_at),
        created_at,
        notification_type,
        sender_user_id: notification.text_field("senderUserId"),
        sender_username: notification.text_field("senderUsername"),
        receiver_user_id: notification.text_field("receiverUserId"),
        message: notification.text_field("message"),
        world_id: details.text_field("worldId"),
        world_name: details.text_field("worldName"),
        image_url: first_non_empty([details_image.as_str(), notification_image.as_str()])
            .to_string(),
        invite_message: details.text_field("inviteMessage"),
        request_message: details.text_field("requestMessage"),
        response_message: details.text_field("responseMessage"),
        location: notification.text_field("location"),
        expired,
        seen,
        ..NotificationRecord::default()
    };
    repo.write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

pub(crate) fn upsert_notification_v2(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    notification: &Value,
) -> Result<u64, Error> {
    let id = notification.text_field("id");
    let created_at = notification.text_field("createdAt");
    let notification_type = notification.text_field("type");
    if id.is_empty() || created_at.is_empty() || notification_type.is_empty() {
        return Err(Error::InvalidData(
            "Notification v2 upsert requires id, createdAt, and type.".into(),
        ));
    }
    let repo = NotificationsRepo::new(store);
    let existing = repo.get(owner, &id)?;
    let seq = existing
        .as_ref()
        .map(|r| r.seq)
        .filter(|&s| s != 0)
        .unwrap_or(store.next_live_seq()?);
    let seen = bool_field(notification.get("seen")) || existing.as_ref().is_some_and(|r| r.seen);
    if let Some(prev) = &existing {
        NotificationsRepo::remove_indexes(batch, owner, prev)?;
    }
    let rec = NotificationRecord {
        id,
        version: Some(NotificationVersion::V2),
        seq,
        created_at_ms: parse_iso_to_ms(&created_at),
        created_at,
        updated_at: notification.text_field("updatedAt"),
        expires_at: notification.text_field("expiresAt"),
        notification_type,
        link: notification.text_field("link"),
        link_text: notification.text_field("linkText"),
        message: notification.text_field("message"),
        title: notification.text_field("title"),
        image_url: notification.text_field("imageUrl"),
        seen,
        sender_user_id: notification.text_field("senderUserId"),
        sender_username: notification.text_field("senderUsername"),
        data_json: json_string(notification.get("data"), "{}"),
        responses_json: json_string(notification.get("responses"), "[]"),
        details_json: json_string(notification.get("details"), "{}"),
        ..NotificationRecord::default()
    };
    repo.write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

pub(crate) fn expire_notification(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &NotificationExpiration,
) -> Result<u64, Error> {
    let id = normalize_text(&entry.id);
    if id.is_empty() {
        return Ok(0);
    }
    let repo = NotificationsRepo::new(store);
    let Some(mut rec) = repo.get(owner, &id)? else {
        return Ok(0);
    };
    NotificationsRepo::remove_indexes(batch, owner, &rec)?;
    match rec.effective_version() {
        NotificationVersion::V1 => {
            rec.expired = true;
            rec.seen = true;
        }
        NotificationVersion::V2 => {
            rec.expires_at = entry.expired_at.clone();
            rec.seen = true;
        }
        NotificationVersion::AppLog => {}
    }
    repo.write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

pub(crate) fn update_notification_v2(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    entry: &NotificationV2Update,
) -> Result<u64, Error> {
    let id = normalize_text(&entry.id);
    let Some(updates) = entry.updates.as_object() else {
        return Ok(0);
    };
    if id.is_empty() || updates.is_empty() {
        return Ok(0);
    }
    let repo = NotificationsRepo::new(store);
    let Some(mut rec) = repo.get(owner, &id)? else {
        let mut notification = updates.clone();
        notification.insert("id".into(), Value::String(id));
        notification
            .entry("createdAt")
            .or_insert_with(|| Value::String(entry.received_at.clone()));
        notification
            .entry("created_at")
            .or_insert_with(|| Value::String(entry.received_at.clone()));
        return upsert_notification_v2(store, batch, owner, &Value::Object(notification));
    };

    NotificationsRepo::remove_indexes(batch, owner, &rec)?;
    for (json_key, target) in [
        ("createdAt", &mut rec.created_at),
        ("updatedAt", &mut rec.updated_at),
        ("expiresAt", &mut rec.expires_at),
        ("type", &mut rec.notification_type),
        ("link", &mut rec.link),
        ("linkText", &mut rec.link_text),
        ("message", &mut rec.message),
        ("title", &mut rec.title),
        ("imageUrl", &mut rec.image_url),
        ("senderUserId", &mut rec.sender_user_id),
        ("senderUsername", &mut rec.sender_username),
    ] {
        if let Some(value) = updates.get(json_key) {
            *target = value
                .as_str()
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| value.to_string());
        }
    }
    rec.created_at_ms = parse_iso_to_ms(&rec.created_at);
    if let Some(value) = updates.get("seen") {
        rec.seen = bool_field(Some(value));
    }
    if updates.contains_key("data") {
        rec.data_json = json_string(updates.get("data"), "{}");
    }
    if updates.contains_key("responses") {
        rec.responses_json = json_string(updates.get("responses"), "[]");
    }
    if updates.contains_key("details") {
        rec.details_json = json_string(updates.get("details"), "{}");
    }
    repo.write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

pub(crate) fn mark_notification_seen(
    store: &FjallStore,
    batch: &mut WriteBatch<'_>,
    owner: &str,
    id: &str,
) -> Result<u64, Error> {
    let id = normalize_text(id);
    if id.is_empty() {
        return Ok(0);
    }
    let repo = NotificationsRepo::new(store);
    let Some(mut rec) = repo.get(owner, &id)? else {
        return Ok(0);
    };
    if rec.effective_version() != NotificationVersion::V2 {
        return Ok(0);
    }
    NotificationsRepo::remove_indexes(batch, owner, &rec)?;
    rec.seen = true;
    repo.write_to_batch(batch, owner, &rec)?;
    Ok(1)
}

#[cfg(test)]
mod tests;
