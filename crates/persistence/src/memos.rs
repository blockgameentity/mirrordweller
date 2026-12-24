use std::collections::HashSet;

use vrcx_0_contracts::memos::{
    AvatarMemoOutput, MemoSaveResult, UserMemoOutput, UserNoteOutput, WorldMemoOutput,
};
use vrcx_0_store_fjall::repos::{MemoRecord, MemosRepo};

use crate::common::{normalize_text, now_iso};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::realtime::normalize_user_table_prefix;
use crate::Error;

pub fn memo_get_user(
    db: &DatabaseService,
    user_id: String,
) -> Result<Option<UserMemoOutput>, Error> {
    let user_id = normalize_text(user_id);
    if user_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| {
        Ok(MemosRepo::new(store)
            .get_user_memo(&user_id)?
            .map(|r| UserMemoOutput {
                user_id: r.id,
                edited_at: r.edited_at,
                memo: r.memo,
            }))
    })
}

pub fn memo_list_users(db: &DatabaseService) -> Result<Vec<UserMemoOutput>, Error> {
    db.with_store(|store| {
        Ok(MemosRepo::new(store)
            .list_user_memos()?
            .into_iter()
            .map(|r| UserMemoOutput {
                user_id: r.id,
                edited_at: r.edited_at,
                memo: r.memo,
            })
            .collect())
    })
}

pub fn memo_count_users(db: &DatabaseService) -> Result<usize, Error> {
    db.with_store(|store| Ok(MemosRepo::new(store).count_user_memos()?))
}

pub fn memo_list_users_page(
    db: &DatabaseService,
    limit: i64,
    cursor: Option<(&str, &str)>,
) -> Result<Vec<UserMemoOutput>, Error> {
    let limit = limit.max(1) as usize;
    db.with_store(|store| {
        let mut all = MemosRepo::new(store).list_user_memos()?;
        all.sort_by(|a, b| b.edited_at.cmp(&a.edited_at).then_with(|| a.id.cmp(&b.id)));
        let iter = all.into_iter().filter(|r| match cursor {
            Some((edited_at, user_id)) => {
                r.edited_at.as_str() < edited_at
                    || (r.edited_at.as_str() == edited_at && r.id.as_str() > user_id)
            }
            None => true,
        });
        Ok(iter
            .take(limit)
            .map(|r| UserMemoOutput {
                user_id: r.id,
                edited_at: r.edited_at,
                memo: r.memo,
            })
            .collect())
    })
}

pub fn memo_get_users_many(
    db: &DatabaseService,
    user_ids: &[String],
) -> Result<Vec<UserMemoOutput>, Error> {
    let ids: HashSet<String> = user_ids
        .iter()
        .map(normalize_text)
        .filter(|id| !id.is_empty())
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    db.with_store(|store| {
        let repo = MemosRepo::new(store);
        let mut out = Vec::with_capacity(ids.len());
        for id in &ids {
            if let Some(r) = repo.get_user_memo(id)? {
                out.push(UserMemoOutput {
                    user_id: r.id,
                    edited_at: r.edited_at,
                    memo: r.memo,
                });
            }
        }
        Ok(out)
    })
}

pub fn memo_list_user_notes(
    db: &DatabaseService,
    owner_user_id: OwnerId,
) -> Result<Vec<UserNoteOutput>, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    if owner_user_id.is_empty() {
        return Ok(Vec::new());
    }
    let owner = normalize_user_table_prefix(&owner_user_id)?;
    db.with_store(|store| {
        Ok(MemosRepo::new(store)
            .list_user_notes(&owner)?
            .into_iter()
            .map(|r| UserNoteOutput {
                user_id: r.user_id,
                display_name: r.display_name,
                note: r.note,
                created_at: r.created_at,
            })
            .collect())
    })
}

pub fn memo_get_user_notes_many(
    db: &DatabaseService,
    owner_user_id: OwnerId,
    user_ids: &[String],
) -> Result<Vec<UserNoteOutput>, Error> {
    let owner_user_id = normalize_text(owner_user_id.as_str());
    if owner_user_id.is_empty() {
        return Ok(Vec::new());
    }
    let ids: HashSet<String> = user_ids
        .iter()
        .map(normalize_text)
        .filter(|id| !id.is_empty())
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let owner = normalize_user_table_prefix(&owner_user_id)?;
    db.with_store(|store| {
        let repo = MemosRepo::new(store);
        let mut out = Vec::with_capacity(ids.len());
        for id in &ids {
            if let Some(r) = repo.get_user_note(&owner, id)? {
                out.push(UserNoteOutput {
                    user_id: r.user_id,
                    display_name: r.display_name,
                    note: r.note,
                    created_at: r.created_at,
                });
            }
        }
        Ok(out)
    })
}

pub fn memo_get_world(
    db: &DatabaseService,
    world_id: String,
) -> Result<Option<WorldMemoOutput>, Error> {
    let world_id = normalize_text(world_id);
    if world_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| {
        Ok(MemosRepo::new(store)
            .get_world_memo(&world_id)?
            .map(|r| WorldMemoOutput {
                world_id: r.id,
                edited_at: r.edited_at,
                memo: r.memo,
            }))
    })
}

pub fn memo_get_worlds_many(
    db: &DatabaseService,
    world_ids: &[String],
) -> Result<Vec<WorldMemoOutput>, Error> {
    let ids: HashSet<String> = world_ids
        .iter()
        .map(normalize_text)
        .filter(|id| !id.is_empty())
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    db.with_store(|store| {
        let repo = MemosRepo::new(store);
        let mut out = Vec::with_capacity(ids.len());
        for id in &ids {
            if let Some(r) = repo.get_world_memo(id)? {
                out.push(WorldMemoOutput {
                    world_id: r.id,
                    edited_at: r.edited_at,
                    memo: r.memo,
                });
            }
        }
        Ok(out)
    })
}

pub fn memo_get_avatar(
    db: &DatabaseService,
    avatar_id: String,
) -> Result<Option<AvatarMemoOutput>, Error> {
    let avatar_id = normalize_text(avatar_id);
    if avatar_id.is_empty() {
        return Ok(None);
    }
    db.with_store(|store| {
        Ok(MemosRepo::new(store)
            .get_avatar_memo(&avatar_id)?
            .map(|r| AvatarMemoOutput {
                avatar_id: r.id,
                edited_at: r.edited_at,
                memo: r.memo,
            }))
    })
}

pub fn memo_save_user(
    db: &DatabaseService,
    user_id: String,
    memo: String,
) -> Result<MemoSaveResult, Error> {
    save_memo_kind(db, MemoKind::User, user_id, memo)
}

pub fn memo_save_world(
    db: &DatabaseService,
    world_id: String,
    memo: String,
) -> Result<MemoSaveResult, Error> {
    save_memo_kind(db, MemoKind::World, world_id, memo)
}

pub fn memo_save_avatar(
    db: &DatabaseService,
    avatar_id: String,
    memo: String,
) -> Result<MemoSaveResult, Error> {
    save_memo_kind(db, MemoKind::Avatar, avatar_id, memo)
}

enum MemoKind {
    User,
    World,
    Avatar,
}

fn save_memo_kind(
    db: &DatabaseService,
    kind: MemoKind,
    entity_id: String,
    memo: String,
) -> Result<MemoSaveResult, Error> {
    let normalized_id = normalize_text(entity_id);
    if normalized_id.is_empty() {
        return Err(Error::Custom("memo save requires an entity id".into()));
    }
    let edited_at = if memo.is_empty() {
        String::new()
    } else {
        now_iso()
    };
    let record = MemoRecord {
        id: normalized_id.clone(),
        edited_at: edited_at.clone(),
        memo: memo.clone(),
    };
    db.with_store(|store| {
        let repo = MemosRepo::new(store);
        match kind {
            MemoKind::User => repo.save_user_memo(&record)?,
            MemoKind::World => repo.save_world_memo(&record)?,
            MemoKind::Avatar => repo.save_avatar_memo(&record)?,
        }
        Ok(())
    })?;
    Ok(MemoSaveResult {
        entity_id: normalized_id,
        edited_at,
        memo,
    })
}

#[cfg(test)]
mod tests;
