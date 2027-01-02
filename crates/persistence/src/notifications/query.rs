use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use vrcx_0_core::notification_group::{notification_group_key, NotificationGroupFacts};
use vrcx_0_core::text::contains_lowercase_query_case_insensitive;
use vrcx_0_store_fjall::{
    NotificationQuery, NotificationRecord, NotificationVersion, NotificationsRepo,
};

use crate::common::{normalize_text, now_iso, parse_json_value, value_as_string};
use crate::database::DatabaseService;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

use super::types::*;

fn notification_date_millis(value: &str) -> i64 {
    DateTime::parse_from_rfc3339(value)
        .map(|date| date.timestamp_millis())
        .unwrap_or(0)
}

fn notification_expires_at_expired(value: &str, now: DateTime<Utc>) -> bool {
    if value.trim().is_empty() {
        return false;
    }
    DateTime::parse_from_rfc3339(value)
        .map(|date| date <= now)
        .unwrap_or(false)
}

fn notification_value_matches_search(value: &Value, key: &str, search_lower: &str) -> bool {
    let Some(entry) = value.as_object().and_then(|object| object.get(key)) else {
        return false;
    };
    if let Some(text) = entry.as_str() {
        return contains_lowercase_query_case_insensitive(text, search_lower);
    }
    let text = value_as_string(entry);
    contains_lowercase_query_case_insensitive(&text, search_lower)
}

fn notification_matches_prepared_search(
    notification: &NotificationListItemOutput,
    search_lower: &str,
) -> bool {
    if search_lower.is_empty() {
        return true;
    }

    contains_lowercase_query_case_insensitive(&notification.r#type, search_lower)
        || contains_lowercase_query_case_insensitive(&notification.sender_username, search_lower)
        || contains_lowercase_query_case_insensitive(&notification.sender_user_id, search_lower)
        || contains_lowercase_query_case_insensitive(&notification.title, search_lower)
        || contains_lowercase_query_case_insensitive(&notification.message, search_lower)
        || contains_lowercase_query_case_insensitive(&notification.link_text, search_lower)
        || contains_lowercase_query_case_insensitive(&notification.link, search_lower)
        || notification_value_matches_search(&notification.details, "worldName", search_lower)
        || notification_value_matches_search(&notification.details, "worldId", search_lower)
        || notification_value_matches_search(&notification.details, "inviteMessage", search_lower)
        || notification_value_matches_search(&notification.details, "requestMessage", search_lower)
        || notification_value_matches_search(&notification.details, "responseMessage", search_lower)
        || notification_value_matches_search(&notification.data, "groupName", search_lower)
}

fn with_group_key(mut notification: NotificationListItemOutput) -> NotificationListItemOutput {
    notification.group_key = notification_group_key(&NotificationGroupFacts {
        kind: &notification.r#type,
        sender_user_id: &notification.sender_user_id,
        data: &notification.data,
        details: &notification.details,
    });
    notification
}

fn v1_row_from_record(rec: NotificationRecord) -> NotificationV1RowOutput {
    NotificationV1RowOutput {
        id: rec.id,
        created_at: rec.created_at,
        r#type: rec.notification_type,
        sender_user_id: rec.sender_user_id,
        sender_username: rec.sender_username,
        receiver_user_id: rec.receiver_user_id,
        message: rec.message,
        world_id: rec.world_id,
        world_name: rec.world_name,
        image_url: rec.image_url,
        invite_message: rec.invite_message,
        request_message: rec.request_message,
        response_message: rec.response_message,
        location: rec.location,
        expired: i64::from(rec.expired),
        seen: i64::from(rec.seen),
    }
}

fn v2_row_from_record(rec: NotificationRecord) -> NotificationV2RowOutput {
    NotificationV2RowOutput {
        id: rec.id,
        created_at: rec.created_at,
        updated_at: rec.updated_at,
        expires_at: rec.expires_at,
        r#type: rec.notification_type,
        link: rec.link,
        link_text: rec.link_text,
        message: rec.message,
        title: rec.title,
        image_url: rec.image_url,
        seen: i64::from(rec.seen),
        sender_user_id: rec.sender_user_id,
        sender_username: rec.sender_username,
        data: rec.data_json,
        responses: rec.responses_json,
        details: rec.details_json,
    }
}

fn app_from_record(rec: NotificationRecord) -> AppNotification {
    AppNotification {
        id: rec.id,
        created_at: rec.created_at,
        r#type: rec.notification_type,
        subject_id: rec.subject_id,
        subject_name: rec.subject_name,
        image_url: rec.image_url,
        message_key: rec.message_key,
        message_params: serde_json::from_str(&rec.message_params_json).unwrap_or_default(),
    }
}

fn notification_v1_list_item(row: NotificationV1RowOutput) -> NotificationListItemOutput {
    let details = json!({
        "worldId": row.world_id,
        "worldName": row.world_name,
        "imageUrl": row.image_url,
        "inviteMessage": row.invite_message,
        "requestMessage": row.request_message,
        "responseMessage": row.response_message,
    });
    with_group_key(NotificationListItemOutput {
        id: row.id,
        version: 1,
        created_at: row.created_at.clone(),
        created_at_legacy: row.created_at,
        updated_at: String::new(),
        expires_at: String::new(),
        r#type: row.r#type,
        link: String::new(),
        link_text: String::new(),
        message: row.message,
        title: String::new(),
        image_url: row.image_url,
        seen: row.seen == 1,
        sender_user_id: row.sender_user_id,
        sender_username: row.sender_username,
        receiver_user_id: row.receiver_user_id,
        data: json!({}),
        responses: json!([]),
        details,
        location: row.location,
        expired: row.expired == 1,
        group_key: None,
    })
}

fn notification_v2_list_item(
    row: NotificationV2RowOutput,
    now: DateTime<Utc>,
) -> NotificationListItemOutput {
    let expires_at = row.expires_at;
    let expired = notification_expires_at_expired(&expires_at, now);
    let data = parse_json_value(&Value::String(row.data), json!({}));
    let responses = parse_json_value(&Value::String(row.responses), json!([]));
    let details = parse_json_value(&Value::String(row.details), json!({}));
    with_group_key(NotificationListItemOutput {
        id: row.id,
        version: 2,
        created_at: row.created_at.clone(),
        created_at_legacy: row.created_at,
        updated_at: row.updated_at,
        expires_at,
        r#type: row.r#type,
        link: row.link,
        link_text: row.link_text,
        message: row.message,
        title: row.title,
        image_url: row.image_url,
        seen: row.seen == 1,
        sender_user_id: row.sender_user_id,
        sender_username: row.sender_username,
        receiver_user_id: String::new(),
        data: if data.is_object() { data } else { json!({}) },
        responses: if responses.is_array() {
            responses
        } else {
            json!([])
        },
        details: if details.is_object() {
            details
        } else {
            json!({})
        },
        location: String::new(),
        expired,
        group_key: None,
    })
}

fn notification_push_dedup(
    deduped: &mut HashMap<String, NotificationListItemOutput>,
    notification: NotificationListItemOutput,
) {
    if notification.id.trim().is_empty() {
        return;
    }
    let should_replace = deduped
        .get(&notification.id)
        .map(|existing| notification.version >= existing.version)
        .unwrap_or(true);
    if should_replace {
        deduped.insert(notification.id.clone(), notification);
    }
}

pub fn notification_rows_query(
    db: &DatabaseService,
    query: NotificationRowsQueryInput,
) -> Result<NotificationRowsOutput, Error> {
    let owner = normalize_text(query.user_id);
    if owner.is_empty() {
        return Ok(NotificationRowsOutput {
            v1_rows: Vec::new(),
            v2_rows: Vec::new(),
            unseen_v2_rows: Vec::new(),
        });
    }
    normalize_user_table_prefix(&owner)?;
    let limit = if query.per_table_limit > 0 {
        query.per_table_limit as usize
    } else {
        500
    };
    let types: Vec<String> = query
        .filters
        .into_iter()
        .map(normalize_text)
        .filter(|v| !v.is_empty())
        .collect();
    let now = now_iso();

    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        let v1_rows = repo
            .query(
                &owner,
                &NotificationQuery {
                    types: types.clone(),
                    version: Some(NotificationVersion::V1),
                    limit,
                    ..NotificationQuery::default()
                },
            )?
            .into_iter()
            .map(v1_row_from_record)
            .collect();
        let v2_rows = repo
            .query(
                &owner,
                &NotificationQuery {
                    types,
                    version: Some(NotificationVersion::V2),
                    limit,
                    ..NotificationQuery::default()
                },
            )?
            .into_iter()
            .map(v2_row_from_record)
            .collect();
        let unseen_v2_rows = if query.include_unseen {
            repo.query(
                &owner,
                &NotificationQuery {
                    version: Some(NotificationVersion::V2),
                    unseen_only: true,
                    limit: usize::MAX,
                    ..NotificationQuery::default()
                },
            )?
            .into_iter()
            .filter(|rec| rec.expires_at.trim().is_empty() || rec.expires_at > now)
            .map(v2_row_from_record)
            .collect()
        } else {
            Vec::new()
        };
        Ok(NotificationRowsOutput {
            v1_rows,
            v2_rows,
            unseen_v2_rows,
        })
    })
}

pub fn notification_has_unseen_action_required(
    db: &DatabaseService,
    user_id: impl AsRef<str>,
) -> Result<bool, Error> {
    let owner = normalize_text(user_id.as_ref());
    if owner.is_empty() {
        return Ok(false);
    }
    normalize_user_table_prefix(&owner)?;
    let now = now_iso();

    db.with_store(|store| {
        let unseen = NotificationsRepo::new(store).query(
            &owner,
            &NotificationQuery {
                unseen_only: true,
                limit: usize::MAX,
                ..NotificationQuery::default()
            },
        )?;
        Ok(unseen.into_iter().any(|rec| match rec.effective_version() {
            NotificationVersion::V1 => rec.notification_type == "friendRequest" && !rec.expired,
            NotificationVersion::V2 => rec.expires_at.trim().is_empty() || rec.expires_at > now,
            NotificationVersion::AppLog => false,
        }))
    })
}

pub fn notification_list_query(
    db: &DatabaseService,
    query: NotificationListQueryInput,
) -> Result<Vec<NotificationListItemOutput>, Error> {
    let owner = normalize_text(query.user_id);
    if owner.is_empty() {
        return Ok(Vec::new());
    }
    normalize_user_table_prefix(&owner)?;
    let per_table_limit = if query.per_table_limit > 0 {
        query.per_table_limit as usize
    } else {
        500
    };
    let final_limit = if query.limit > 0 {
        query.limit as usize
    } else {
        500
    };
    let search = normalize_text(query.search);
    let search_lower = search.to_lowercase();
    let now = Utc::now();
    let now_str = now_iso();
    let types: Vec<String> = query
        .filters
        .iter()
        .map(normalize_text)
        .filter(|v| !v.is_empty())
        .collect();
    let filter_set: HashSet<String> = types.iter().cloned().collect();

    db.with_store(|store| {
        let repo = NotificationsRepo::new(store);
        let all = repo.query(
            &owner,
            &NotificationQuery {
                types,
                limit: usize::MAX,
                ..NotificationQuery::default()
            },
        )?;
        let mut deduped = HashMap::new();
        let mut v1_count = 0usize;
        let mut v2_count = 0usize;
        let mut app_count = 0usize;

        for rec in all {
            match rec.effective_version() {
                NotificationVersion::AppLog => {
                    if app_count < per_table_limit {
                        let item = app_from_record(rec).list_item();
                        if notification_matches_prepared_search(&item, &search_lower) {
                            notification_push_dedup(&mut deduped, item);
                            app_count += 1;
                        }
                    }
                }
                NotificationVersion::V1 => {
                    if v1_count < per_table_limit {
                        let item = notification_v1_list_item(v1_row_from_record(rec));
                        if notification_matches_prepared_search(&item, &search_lower) {
                            notification_push_dedup(&mut deduped, item);
                            v1_count += 1;
                        }
                    }
                }
                NotificationVersion::V2 => {
                    let is_unseen_active = query.include_unseen
                        && !rec.seen
                        && (rec.expires_at.trim().is_empty() || rec.expires_at > now_str);
                    if v2_count < per_table_limit || is_unseen_active {
                        let item = notification_v2_list_item(v2_row_from_record(rec), now);
                        if is_unseen_active
                            || notification_matches_prepared_search(&item, &search_lower)
                        {
                            notification_push_dedup(&mut deduped, item);
                            if !is_unseen_active {
                                v2_count += 1;
                            }
                        }
                    }
                }
            }
        }

        let mut keyed: Vec<(i64, NotificationListItemOutput)> = deduped
            .into_values()
            .filter(|n| filter_set.is_empty() || filter_set.contains(&n.r#type))
            .filter(|n| notification_matches_prepared_search(n, &search_lower))
            .map(|n| (notification_date_millis(&n.created_at), n))
            .collect();
        keyed.sort_by(|left, right| {
            right
                .0
                .cmp(&left.0)
                .then_with(|| right.1.id.cmp(&left.1.id))
        });
        keyed.truncate(final_limit);
        Ok(keyed.into_iter().map(|(_, item)| item).collect())
    })
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use serde_json::json;

    use super::*;

    fn v1_row() -> NotificationV1RowOutput {
        NotificationV1RowOutput {
            id: "notif_v1".into(),
            created_at: "2026-06-22T10:30:00Z".into(),
            r#type: "friendRequest".into(),
            sender_user_id: "usr_sender".into(),
            sender_username: "Sender Name".into(),
            receiver_user_id: "usr_receiver".into(),
            message: "Let's be friends".into(),
            world_id: "wrld_invite".into(),
            world_name: "Invite World".into(),
            image_url: "https://images.example/world.png".into(),
            invite_message: "Join here".into(),
            request_message: "Can I join?".into(),
            response_message: "Accepted".into(),
            location: "wrld_invite:12345".into(),
            expired: 1,
            seen: 1,
        }
    }

    fn v2_row() -> NotificationV2RowOutput {
        NotificationV2RowOutput {
            id: "notif_v2".into(),
            created_at: "2026-06-22T11:00:00Z".into(),
            updated_at: "2026-06-22T11:01:00Z".into(),
            expires_at: "2026-06-23T11:00:00Z".into(),
            r#type: "invite".into(),
            link: "https://vrchat.com/home/world/wrld_2".into(),
            link_text: "Open World".into(),
            message: "Meet at the portal".into(),
            title: "World Invite".into(),
            image_url: "https://images.example/invite.png".into(),
            seen: 1,
            sender_user_id: "usr_sender_v2".into(),
            sender_username: "Sender Two".into(),
            data: r#"{"groupName":"Group Alpha"}"#.into(),
            responses: r#"[{"responseType":"accept"}]"#.into(),
            details: r#"{"worldId":"wrld_2","worldName":"Second World"}"#.into(),
        }
    }

    #[test]
    fn parses_notification_dates_and_expiration_boundaries() {
        let now = Utc.with_ymd_and_hms(2026, 6, 22, 10, 30, 0).unwrap();

        assert_eq!(
            notification_date_millis("2026-06-22T10:30:00Z"),
            1_782_124_200_000
        );
        assert_eq!(notification_date_millis("not-a-date"), 0);
        assert!(notification_expires_at_expired("2026-06-22T10:30:00Z", now));
        assert!(!notification_expires_at_expired(
            "2026-06-22T10:30:01Z",
            now
        ));
        assert!(!notification_expires_at_expired("", now));
        assert!(!notification_expires_at_expired("not-a-date", now));
    }

    #[test]
    fn maps_v1_rows_to_legacy_notification_list_items() {
        let item = notification_v1_list_item(v1_row());

        assert_eq!(item.id, "notif_v1");
        assert_eq!(item.version, 1);
        assert_eq!(item.created_at, "2026-06-22T10:30:00Z");
        assert_eq!(item.created_at_legacy, "2026-06-22T10:30:00Z");
        assert_eq!(item.r#type, "friendRequest");
        assert_eq!(item.message, "Let's be friends");
        assert!(item.seen);
        assert_eq!(item.sender_user_id, "usr_sender");
        assert_eq!(item.sender_username, "Sender Name");
        assert_eq!(item.receiver_user_id, "usr_receiver");
        assert!(item.data.as_object().unwrap().is_empty());
        assert_eq!(item.responses, json!([]));
        assert_eq!(item.details["worldId"], "wrld_invite");
        assert_eq!(item.details["worldName"], "Invite World");
        assert_eq!(item.details["inviteMessage"], "Join here");
        assert!(item.expired);
    }

    #[test]
    fn maps_v2_rows_to_notification_list_items_and_sanitizes_json_shapes() {
        let now = Utc.with_ymd_and_hms(2026, 6, 22, 12, 0, 0).unwrap();
        let item = notification_v2_list_item(v2_row(), now);

        assert_eq!(item.id, "notif_v2");
        assert_eq!(item.version, 2);
        assert_eq!(item.updated_at, "2026-06-22T11:01:00Z");
        assert_eq!(item.expires_at, "2026-06-23T11:00:00Z");
        assert_eq!(item.r#type, "invite");
        assert_eq!(item.link_text, "Open World");
        assert!(item.seen);
        assert!(item.receiver_user_id.is_empty());
        assert_eq!(item.data["groupName"], "Group Alpha");
        assert_eq!(item.responses[0]["responseType"], "accept");
        assert_eq!(item.details["worldName"], "Second World");
        assert!(!item.expired);

        let dirty_item = notification_v2_list_item(
            NotificationV2RowOutput {
                data: "[]".into(),
                responses: "{}".into(),
                details: "not-json".into(),
                expires_at: "2026-06-22T10:00:00Z".into(),
                ..v2_row()
            },
            now,
        );

        assert!(dirty_item.data.as_object().unwrap().is_empty());
        assert_eq!(dirty_item.responses, json!([]));
        assert!(dirty_item.details.as_object().unwrap().is_empty());
        assert!(dirty_item.expired);
    }

    #[test]
    fn matches_notification_search_and_filters_across_projected_fields() {
        let item = notification_v2_list_item(v2_row(), Utc::now());

        assert!(notification_matches_prepared_search(&item, ""));
        assert!(notification_matches_prepared_search(&item, "sender two"));
        assert!(notification_matches_prepared_search(&item, "wrld_2"));
        assert!(notification_matches_prepared_search(&item, "second world"));
        assert!(notification_matches_prepared_search(&item, "group alpha"));
        assert!(!notification_matches_prepared_search(&item, "missing text"));

        let matches_filters = |filters: &[String]| {
            let filter_set = filters
                .iter()
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .collect::<std::collections::HashSet<_>>();
            filter_set.is_empty() || filter_set.contains(item.r#type.as_str())
        };
        assert!(matches_filters(&[]));
        assert!(matches_filters(&["".into(), "invite".into()]));
        assert!(!matches_filters(&["friendRequest".into()]));
    }

    #[test]
    fn matches_text_from_json_values_for_known_keys() {
        let value = json!({
            "worldName": "World",
            "count": 7,
            "enabled": true,
            "missing": null
        });

        assert!(notification_value_matches_search(
            &value,
            "worldName",
            "world"
        ));
        assert!(notification_value_matches_search(&value, "count", "7"));
        assert!(notification_value_matches_search(&value, "enabled", "true"));
        assert!(!notification_value_matches_search(
            &value, "missing", "null"
        ));
        assert!(!notification_value_matches_search(
            &json!("not-object"),
            "worldName",
            "world"
        ));
    }
}
