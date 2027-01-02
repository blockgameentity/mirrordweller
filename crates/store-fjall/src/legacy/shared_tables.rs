//! The parts of the old database that belong to nobody in particular, or that name
//! their owner in a column: caches, memos, screenshots, favorites and the game log.

use super::source::{table_tag, RowCols, SourceRow};
use crate::keys::{migrated_seq, parse_iso_to_ms, world_id_from_location};
use crate::partition::Partition;
use crate::repos::cache_entities::{
    AvatarTagRecord, AvatarsRepo, BrowseHistoryKind, BrowseHistoryRecord, CacheEntityRecord,
};
use crate::repos::cookies::CookiesRepo;
use crate::repos::favorites::{
    FavoriteGroupRecord, FavoriteItemRecord, FavoriteKind, FavoritesRepo,
    SavedGroupCollectionRecord,
};
use crate::repos::game_log::{GameLogKind, GameLogRecord, GameLogRepo};
use crate::repos::memos::MemoRecord;
use crate::repos::screenshot_cache::{
    ScreenshotFileRecord, ScreenshotMetaCacheRecord, ScreenshotThumbnailRecord,
};
use crate::repos::screenshot_favorites::ScreenshotFavoriteRecord;
use crate::store::{Result, WriteBatch};
use rusqlite::Row;

/// Writes the row if its table is one of the shared ones, and says whether it was.
pub(super) fn import_shared(source: &SourceRow<'_>, batch: &mut WriteBatch<'_>) -> Result<bool> {
    let SourceRow {
        store,
        owners,
        cols,
        row,
        rowid,
        lower,
    } = *source;
    let fav_repo = FavoritesRepo::new(store);
    let cookies_repo = CookiesRepo::new(store);

    if lower == "cookies" {
        let key = cols.text(row, "key");
        let val = cols.text(row, "value");
        cookies_repo.set(&key, &val)?;
        return Ok(true);
    }
    if lower == "cache_world" {
        let rec = read_cache_entity(cols, row);
        if !rec.id.is_empty() {
            batch.put_typed(Partition::Worlds, rec.id.as_bytes(), &rec)?;
        }
        return Ok(true);
    }
    if lower == "cache_avatar" {
        let rec = read_cache_entity(cols, row);
        if !rec.id.is_empty() {
            batch.put_typed(
                Partition::Avatars,
                crate::keys::tagged_entity_key(crate::keys::tags::PRIMARY, "", &rec.id),
                &rec,
            )?;
        }
        return Ok(true);
    }
    if lower == "avatar_tags" {
        let rec = AvatarTagRecord {
            avatar_id: cols.text(row, "avatar_id"),
            tag: cols.text(row, "tag"),
            color: cols.opt_text(row, "color"),
        };
        AvatarsRepo::new(store).set_tag(&rec)?;
        return Ok(true);
    }
    if lower == "memos" {
        let rec = MemoRecord {
            id: cols.text(row, "user_id"),
            edited_at: cols.text(row, "edited_at"),
            memo: cols.text(row, "memo"),
        };
        batch.put_typed(
            Partition::Memos,
            crate::keys::tagged_entity_key(b'u', "", &rec.id),
            &rec,
        )?;
        return Ok(true);
    }
    if lower == "world_memos" {
        let rec = MemoRecord {
            id: cols.text(row, "world_id"),
            edited_at: cols.text(row, "edited_at"),
            memo: cols.text(row, "memo"),
        };
        batch.put_typed(
            Partition::Memos,
            crate::keys::tagged_entity_key(b'w', "", &rec.id),
            &rec,
        )?;
        return Ok(true);
    }
    if lower == "avatar_memos" {
        let rec = MemoRecord {
            id: cols.text(row, "avatar_id"),
            edited_at: cols.text(row, "edited_at"),
            memo: cols.text(row, "memo"),
        };
        batch.put_typed(
            Partition::Memos,
            crate::keys::tagged_entity_key(b'a', "", &rec.id),
            &rec,
        )?;
        return Ok(true);
    }
    if lower == "favorite_screenshot" {
        let rec = ScreenshotFavoriteRecord {
            path: cols.text(row, "path"),
            size_bytes: cols.i64(row, "size_bytes"),
            sha256: cols.text(row, "sha256"),
            created_at: cols.text(row, "created_at"),
        };
        batch.put_typed(Partition::ScreenshotFavorites, rec.path.as_bytes(), &rec)?;
        return Ok(true);
    }
    if lower == "cache" {
        let rec = ScreenshotMetaCacheRecord {
            file_path: cols.text(row, "file_path"),
            metadata: cols.opt_text(row, "metadata"),
            cached_at: cols.i64(row, "cached_at"),
        };
        batch.put_typed(
            Partition::ScreenshotCache,
            crate::keys::tagged_entity_key(b'c', "", &rec.file_path),
            &rec,
        )?;
        return Ok(true);
    }
    if lower == "screenshot_files" {
        let rec = ScreenshotFileRecord {
            path: cols.text(row, "path"),
            scan_root: cols.text(row, "scan_root"),
            folder_path: cols.text(row, "folder_path"),
            file_name: cols.text(row, "file_name"),
            size_bytes: cols.i64(row, "size_bytes"),
            modified_at: cols.i64(row, "modified_at"),
            created_at: cols.opt_i64(row, "created_at"),
            width: cols.opt_i64(row, "width").map(|v| v as i32),
            height: cols.opt_i64(row, "height").map(|v| v as i32),
            world_id: cols.opt_text(row, "world_id"),
            world_name: cols.opt_text(row, "world_name"),
            captured_at: cols.opt_text(row, "captured_at"),
            captured_at_ms: cols.i64(row, "captured_at_ms"),
            metadata_json: cols.opt_text(row, "metadata_json"),
            index_version: cols.i64(row, "index_version"),
            indexed_at: cols.i64(row, "indexed_at"),
            error: cols.opt_text(row, "error"),
        };
        batch.put_typed(
            Partition::ScreenshotCache,
            crate::keys::tagged_entity_key(b'f', &rec.scan_root, &rec.path),
            &rec,
        )?;
        return Ok(true);
    }
    if lower == "screenshot_thumbnail_cache" {
        let rec = ScreenshotThumbnailRecord {
            thumb_path: cols.text(row, "thumb_path"),
            source_path: cols.text(row, "source_path"),
            cache_key: cols.text(row, "cache_key"),
            size_bytes: cols.i64(row, "size_bytes"),
            modified_at: cols.i64(row, "modified_at"),
            created_at: cols.i64(row, "created_at"),
            last_used_at: cols.i64(row, "last_used_at"),
        };
        batch.put_typed(
            Partition::ScreenshotCache,
            crate::keys::tagged_entity_key(b't', "", &rec.thumb_path),
            &rec,
        )?;
        return Ok(true);
    }
    if lower == "vrcx0_favorite_group" {
        let kind = FavoriteKind::parse(&cols.text(row, "kind")).unwrap_or(FavoriteKind::Friend);
        let owner_scope = owners
            .owner_for_row_id(cols.i64(row, "owner_id"))
            .to_owned();
        let rec = FavoriteGroupRecord {
            id: cols.opt_i64(row, "id").unwrap_or(rowid),
            kind,
            owner_scope,
            name: cols.text(row, "name"),
            sort_order: cols.i64(row, "sort_order"),
            created_at: cols.text(row, "created_at"),
        };
        fav_repo.upsert_group(&rec)?;
        return Ok(true);
    }
    if lower == "vrcx0_favorite_item" {
        let rec = FavoriteItemRecord {
            id: cols.opt_i64(row, "id").unwrap_or(rowid),
            group_id: cols.i64(row, "group_id"),
            entity_id: cols.text(row, "entity_id"),
            sort_order: cols.opt_i64(row, "sort_order"),
            created_at: cols.text(row, "created_at"),
        };
        fav_repo.upsert_local(&rec)?;
        return Ok(true);
    }
    if lower == "favorite_group_collection" {
        let owner_scope = owners
            .owner_for_row_id(cols.i64(row, "owner_id"))
            .to_owned();
        let raw_ids = cols.text(row, "group_ids");
        let group_ids: Vec<String> = serde_json::from_str(&raw_ids).unwrap_or_default();
        let rec = SavedGroupCollectionRecord {
            id: cols.text(row, "id"),
            owner_scope,
            name: cols.text(row, "name"),
            group_ids,
            created_at: cols.text(row, "created_at"),
        };
        fav_repo.upsert_saved_group_collection(&rec)?;
        return Ok(true);
    }
    if lower == "browse_history" {
        let kind = BrowseHistoryKind::parse(&cols.text(row, "entity_kind"))
            .unwrap_or(BrowseHistoryKind::World);
        let last_viewed_at = cols.text(row, "last_viewed_at");
        let rec = BrowseHistoryRecord {
            owner_user_id: cols.text(row, "owner_user_id"),
            entity_kind: kind,
            entity_id: cols.text(row, "entity_id"),
            title: cols.text(row, "title"),
            image_url: cols.text(row, "image_url"),
            first_viewed_at: cols.text(row, "first_viewed_at"),
            last_viewed_at_ms: parse_iso_to_ms(&last_viewed_at),
            last_viewed_at,
            view_count: cols.i64(row, "view_count"),
        };
        let pk = crate::keys::composite_key(
            crate::keys::tags::PRIMARY,
            &rec.owner_user_id,
            rec.entity_kind.as_str(),
            &rec.entity_id,
        );
        batch.put_typed(Partition::BrowseHistory, pk, &rec)?;
        return Ok(true);
    }
    Ok(false)
}

/// Writes the row if its table is part of the game log, and says whether it was.
pub(super) fn import_game_log(source: &SourceRow<'_>, batch: &mut WriteBatch<'_>) -> Result<bool> {
    let SourceRow {
        store,
        owners,
        cols,
        row,
        rowid,
        lower,
    } = *source;
    let gamelog_repo = GameLogRepo::new(store);

    if let Some((kind, tag)) = match lower {
        "gamelog_location" => Some((GameLogKind::Location, table_tag::GL_LOCATION)),
        "gamelog_join_leave" => Some((GameLogKind::JoinLeave, table_tag::GL_JOIN_LEAVE)),
        "gamelog_portal_spawn" => Some((GameLogKind::PortalSpawn, table_tag::GL_PORTAL_SPAWN)),
        "gamelog_video_play" => Some((GameLogKind::VideoPlay, table_tag::GL_VIDEO_PLAY)),
        "gamelog_resource_load" => Some((GameLogKind::ResourceLoad, table_tag::GL_RESOURCE_LOAD)),
        "gamelog_event" => Some((GameLogKind::Event, table_tag::GL_EVENT)),
        "gamelog_external" => Some((GameLogKind::External, table_tag::GL_EXTERNAL)),
        _ => None,
    } {
        let owner = owners.owner_for_row_id(cols.i64(row, "owner_id"));
        let created_at = cols.text(row, "created_at");
        let location = cols.text(row, "location");
        let mut world_id = cols.text(row, "world_id");
        if world_id.is_empty() && !location.is_empty() {
            world_id = world_id_from_location(&location).to_owned();
        }
        let id_val = cols.opt_i64(row, "id").unwrap_or(rowid);
        let rec = GameLogRecord {
            seq: migrated_seq(tag, id_val),
            kind: Some(kind),
            created_at_ms: parse_iso_to_ms(&created_at),
            created_at,
            location,
            world_id,
            world_name: cols.text(row, "world_name"),
            group_name: cols.text(row, "group_name"),
            event_type: cols.text(row, "type"),
            display_name: cols.text(row, "display_name"),
            user_id: cols.text(row, "user_id"),
            time_ms: cols.i64(row, "time"),
            instance_id: cols.text(row, "instance_id"),
            video_url: cols.text(row, "video_url"),
            video_name: cols.text(row, "video_name"),
            video_id: cols.text(row, "video_id"),
            resource_url: cols.text(row, "resource_url"),
            resource_type: cols.text(row, "resource_type"),
            data: cols.text(row, "data"),
            message: cols.text(row, "message"),
        };
        gamelog_repo.write_to_batch(batch, owner, &rec)?;
        return Ok(true);
    }
    Ok(false)
}

fn read_cache_entity(cols: &RowCols<'_>, row: &Row<'_>) -> CacheEntityRecord {
    CacheEntityRecord {
        id: cols.text(row, "id"),
        added_at: cols.text(row, "added_at"),
        author_id: cols.text(row, "author_id"),
        author_name: cols.text(row, "author_name"),
        created_at: cols.text(row, "created_at"),
        description: cols.text(row, "description"),
        image_url: cols.text(row, "image_url"),
        name: cols.text(row, "name"),
        release_status: cols.text(row, "release_status"),
        thumbnail_image_url: cols.text(row, "thumbnail_image_url"),
        updated_at: cols.text(row, "updated_at"),
        version: cols.i64(row, "version"),
    }
}
