use vrcx_0_store_fjall::repos::{GameLogKind, GameLogRecord};

use super::super::store_helpers::seq_to_row_id;
use super::*;

pub(crate) fn game_log_row_from_record(
    rec: &GameLogRecord,
    include_extra: bool,
) -> GameLogRowOutput {
    let event_type = match rec.effective_kind() {
        GameLogKind::Location => "Location".to_owned(),
        GameLogKind::JoinLeave => rec.event_type.clone(),
        GameLogKind::PortalSpawn => "PortalSpawn".to_owned(),
        GameLogKind::VideoPlay => "VideoPlay".to_owned(),
        GameLogKind::Event => "Event".to_owned(),
        GameLogKind::External => "External".to_owned(),
        GameLogKind::ResourceLoad => rec.resource_type.clone(),
    };
    let mut output = GameLogRowOutput {
        row_id: seq_to_row_id(rec.seq),
        created_at: rec.created_at.clone(),
        r#type: event_type.clone(),
        ..GameLogRowOutput::default()
    };
    let opt = |s: &str| {
        if s.is_empty() {
            None
        } else {
            Some(s.to_owned())
        }
    };
    match event_type.as_str() {
        "Location" => {
            output.location = opt(&rec.location);
            output.world_id = opt(&rec.world_id);
            output.world_name = opt(&rec.world_name);
            output.time = Some(rec.time_ms);
            output.group_name = opt(&rec.group_name);
        }
        "OnPlayerJoined" | "OnPlayerLeft" => {
            output.display_name = opt(&rec.display_name);
            output.location = opt(&rec.location);
            output.user_id = opt(&rec.user_id);
            output.time = Some(rec.time_ms);
        }
        "PortalSpawn" => {
            output.display_name = opt(&rec.display_name);
            output.location = opt(&rec.location);
            output.user_id = opt(&rec.user_id);
            output.instance_id = opt(&rec.instance_id);
            output.world_name = opt(&rec.world_name);
        }
        "VideoPlay" => {
            output.video_url = opt(&rec.video_url);
            output.video_name = opt(&rec.video_name);
            output.video_id = opt(&rec.video_id);
            output.location = opt(&rec.location);
            output.display_name = opt(&rec.display_name);
            output.user_id = opt(&rec.user_id);
        }
        "Event" if include_extra => {
            output.data = opt(&rec.data);
        }
        "External" if include_extra => {
            output.message = opt(&rec.message);
            output.display_name = opt(&rec.display_name);
            output.user_id = opt(&rec.user_id);
            output.location = opt(&rec.location);
        }
        "StringLoad" | "ImageLoad" => {
            output.resource_url = opt(&rec.resource_url);
            output.location = opt(&rec.location);
        }
        _ => {}
    }
    output
}

#[derive(Default)]
pub(crate) struct GameLogFilterFlags {
    pub(crate) location: bool,
    pub(crate) onplayerjoined: bool,
    pub(crate) onplayerleft: bool,
    pub(crate) portalspawn: bool,
    pub(crate) event: bool,
    pub(crate) external: bool,
    pub(crate) videoplay: bool,
    pub(crate) stringload: bool,
    pub(crate) imageload: bool,
}

pub(crate) fn game_log_filter_flags(filters: &[String], include_extra: bool) -> GameLogFilterFlags {
    let mut flags = GameLogFilterFlags {
        location: true,
        onplayerjoined: true,
        onplayerleft: true,
        portalspawn: true,
        event: include_extra,
        external: include_extra,
        videoplay: true,
        stringload: true,
        imageload: true,
    };
    let filters = filters
        .iter()
        .map(normalize_text)
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    if filters.is_empty() {
        return flags;
    }
    flags = GameLogFilterFlags::default();
    for filter in filters {
        match filter.as_str() {
            "Location" => flags.location = true,
            "OnPlayerJoined" => flags.onplayerjoined = true,
            "OnPlayerLeft" => flags.onplayerleft = true,
            "PortalSpawn" => flags.portalspawn = true,
            "Event" if include_extra => flags.event = true,
            "External" if include_extra => flags.external = true,
            "VideoPlay" => flags.videoplay = true,
            "StringLoad" => flags.stringload = true,
            "ImageLoad" => flags.imageload = true,
            _ => {}
        }
    }
    flags
}

pub(crate) fn game_log_batch_for_kind(
    kind: GameLogWriteKind,
    entries: Vec<Value>,
) -> GameLogWriteBatch {
    let mut batch = GameLogWriteBatch::default();
    match kind {
        GameLogWriteKind::Location => {
            batch.locations = entries
                .into_iter()
                .map(|entry| GameLogLocationEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    location: object_field_string(&entry, &["location"]),
                    world_id: object_field_string(&entry, &["worldId", "world_id"]),
                    world_name: object_field_string(&entry, &["worldName", "world_name"]),
                    time: value_as_i64(object_field(&entry, "time").unwrap_or(&Value::Null)),
                    group_name: object_field_string(&entry, &["groupName", "group_name"]),
                })
                .collect();
        }
        GameLogWriteKind::LocationTime => {
            batch.location_time_updates = entries
                .into_iter()
                .map(|entry| GameLogLocationTimeUpdate {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    time: value_as_i64(object_field(&entry, "time").unwrap_or(&Value::Null)),
                })
                .collect();
        }
        GameLogWriteKind::JoinLeave => {
            batch.join_leave = entries
                .into_iter()
                .map(|entry| GameLogJoinLeaveEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    event_type: object_field_string(&entry, &["type", "eventType"]),
                    display_name: object_field_string(&entry, &["displayName", "display_name"]),
                    location: object_field_string(&entry, &["location"]),
                    user_id: object_field_string(&entry, &["userId", "user_id"]),
                    world_name: object_field_string(&entry, &["worldName", "world_name"]),
                    time: value_as_i64(object_field(&entry, "time").unwrap_or(&Value::Null)),
                })
                .collect();
        }
        GameLogWriteKind::PortalSpawn => {
            batch.portal_spawns = entries
                .into_iter()
                .map(|entry| GameLogPortalSpawnEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    display_name: object_field_string(&entry, &["displayName", "display_name"]),
                    location: object_field_string(&entry, &["location"]),
                    user_id: object_field_string(&entry, &["userId", "user_id"]),
                    instance_id: object_field_string(&entry, &["instanceId", "instance_id"]),
                    world_name: object_field_string(&entry, &["worldName", "world_name"]),
                })
                .collect();
        }
        GameLogWriteKind::VideoPlay => {
            batch.video_plays = entries
                .into_iter()
                .map(|entry| GameLogVideoPlayEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    video_url: object_field_string(&entry, &["videoUrl", "video_url"]),
                    video_name: object_field_string(&entry, &["videoName", "video_name"]),
                    video_id: object_field_string(&entry, &["videoId", "video_id"]),
                    location: object_field_string(&entry, &["location"]),
                    display_name: object_field_string(&entry, &["displayName", "display_name"]),
                    user_id: object_field_string(&entry, &["userId", "user_id"]),
                })
                .collect();
        }
        GameLogWriteKind::ResourceLoad
        | GameLogWriteKind::StringLoad
        | GameLogWriteKind::ImageLoad => {
            batch.resource_loads = entries
                .into_iter()
                .map(|entry| GameLogResourceLoadEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    resource_url: object_field_string(&entry, &["resourceUrl", "resource_url"]),
                    resource_type: object_field_string(
                        &entry,
                        &["type", "resourceType", "resource_type"],
                    ),
                    location: object_field_string(&entry, &["location"]),
                })
                .collect();
        }
        GameLogWriteKind::Event => {
            batch.events = entries
                .into_iter()
                .map(|entry| GameLogEventEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    data: object_field_string(&entry, &["data"]),
                })
                .collect();
        }
        GameLogWriteKind::External => {
            batch.externals = entries
                .into_iter()
                .map(|entry| GameLogExternalEntry {
                    created_at: object_field_string(&entry, &["created_at", "createdAt"]),
                    message: object_field_string(&entry, &["message"]),
                    display_name: object_field_string(&entry, &["displayName", "display_name"]),
                    user_id: object_field_string(&entry, &["userId", "user_id"]),
                    location: object_field_string(&entry, &["location"]),
                })
                .collect();
        }
    }
    batch
}
