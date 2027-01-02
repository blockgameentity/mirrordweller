pub use vrcx_0_contracts::{FavoriteRow, LocalFavoriteGroup};
use vrcx_0_core::FavoriteEntityKind;
use vrcx_0_store_fjall::keys::{tagged_entity_key, tagged_entity_prefix};
use vrcx_0_store_fjall::{
    FavoriteGroupRecord, FavoriteItemRecord, FavoriteKind, FavoritesRepo, FjallStore, Partition,
};

use crate::common::{normalize_text, now_iso};
use crate::database::DatabaseService;
use crate::ownership::OwnerId;
use crate::Error;

const TAG_GROUP: u8 = b'g';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FavoriteMoveResult {
    pub removed: i64,
    pub added: i64,
}

fn to_store_kind(kind: FavoriteEntityKind) -> FavoriteKind {
    match kind {
        FavoriteEntityKind::Avatar => FavoriteKind::Avatar,
        FavoriteEntityKind::World => FavoriteKind::World,
        FavoriteEntityKind::Friend => FavoriteKind::Friend,
    }
}

fn scope_for(kind: FavoriteEntityKind, owner_user_id: Option<&OwnerId>) -> String {
    match owner_user_id {
        Some(owner) if kind == FavoriteEntityKind::Friend => normalize_text(owner.as_str()),
        _ => String::new(),
    }
}

fn group_to_contract(kind: FavoriteEntityKind, group: &FavoriteGroupRecord) -> LocalFavoriteGroup {
    LocalFavoriteGroup {
        id: group.id,
        kind,
        name: group.name.clone(),
        shared: kind == FavoriteEntityKind::Friend && group.owner_scope.is_empty(),
    }
}

fn all_groups_of_kind(
    store: &FjallStore,
    kind: FavoriteKind,
) -> Result<Vec<FavoriteGroupRecord>, Error> {
    let rows = store.scan_prefix_typed::<FavoriteGroupRecord>(
        Partition::Favorites,
        tagged_entity_prefix(TAG_GROUP, ""),
    )?;
    Ok(rows
        .into_iter()
        .map(|(_, g)| g)
        .filter(|g| g.kind == kind)
        .collect())
}

fn visible_group(
    store: &FjallStore,
    kind: FavoriteKind,
    owner_scope: &str,
    group_id: i64,
) -> Result<FavoriteGroupRecord, Error> {
    let key = tagged_entity_key(TAG_GROUP, "", &format!("{group_id:020}"));
    let Some(group) = store.get_typed::<FavoriteGroupRecord>(Partition::Favorites, key)? else {
        return Err(Error::Custom("Local favorite group was not found.".into()));
    };
    if group.kind != kind || (!group.owner_scope.is_empty() && group.owner_scope != owner_scope) {
        return Err(Error::Custom("Local favorite group was not found.".into()));
    }
    Ok(group)
}

fn name_taken(
    groups: &[FavoriteGroupRecord],
    target_owner_scope: &str,
    name: &str,
    except_group_id: i64,
) -> bool {
    groups.iter().any(|g| {
        if g.id == except_group_id || g.name != name {
            return false;
        }
        if target_owner_scope.is_empty() {
            true
        } else {
            g.owner_scope.is_empty() || g.owner_scope == target_owner_scope
        }
    })
}

pub fn favorite_group_list(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
) -> Result<Vec<LocalFavoriteGroup>, Error> {
    let scope = scope_for(kind, owner_user_id);
    db.with_store(|store| {
        let groups = FavoritesRepo::new(store).list_groups(&scope, to_store_kind(kind))?;
        Ok(groups.iter().map(|g| group_to_contract(kind, g)).collect())
    })
}

pub fn favorite_group_create(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    name: &str,
) -> Result<LocalFavoriteGroup, Error> {
    let name = require_group_name(name)?;
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        let all = all_groups_of_kind(store, skind)?;
        let matching = all.iter().filter(|g| g.name == name).collect::<Vec<_>>();
        // Prefer exact owner scope match, then shared, else conflict.
        if let Some(exact) = matching.iter().find(|g| g.owner_scope == scope) {
            return Ok(group_to_contract(kind, exact));
        }
        if let Some(shared) = matching.iter().find(|g| g.owner_scope.is_empty()) {
            return Ok(group_to_contract(kind, shared));
        }
        if scope.is_empty() && !matching.is_empty() {
            return Err(duplicate_group_name());
        }
        let repo = FavoritesRepo::new(store);
        let group = repo.create_group(&scope, skind, &name, &now_iso())?;
        Ok(group_to_contract(kind, &group))
    })
}

pub fn favorite_group_rename(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    group_id: i64,
    name: &str,
) -> Result<i64, Error> {
    let name = require_group_name(name)?;
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        let mut group = visible_group(store, skind, &scope, group_id)?;
        if group.name == name {
            return Ok(0);
        }
        let all = all_groups_of_kind(store, skind)?;
        if name_taken(&all, &group.owner_scope, &name, group_id) {
            return Err(duplicate_group_name());
        }
        group.name = name;
        FavoritesRepo::new(store).upsert_group(&group)?;
        Ok(1)
    })
}

pub fn favorite_group_delete(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    group_id: i64,
) -> Result<i64, Error> {
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        visible_group(store, skind, &scope, group_id)?;
        let repo = FavoritesRepo::new(store);
        let removed = repo.list_items(group_id)?.len() as i64;
        repo.delete_group(group_id)?;
        Ok(removed)
    })
}

pub fn favorite_group_reorder(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    group_ids: &[i64],
) -> Result<Vec<LocalFavoriteGroup>, Error> {
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        let repo = FavoritesRepo::new(store);
        let current = repo.list_groups(&scope, skind)?;
        let current_ids: Vec<i64> = current.iter().map(|g| g.id).collect();
        let mut order: Vec<i64> = Vec::with_capacity(current.len());
        for group_id in group_ids.iter().chain(current_ids.iter()) {
            if current_ids.contains(group_id) && !order.contains(group_id) {
                order.push(*group_id);
            }
        }
        for (position, group_id) in order.iter().enumerate() {
            if let Some(mut group) = current.iter().find(|g| g.id == *group_id).cloned() {
                group.sort_order = position as i64;
                repo.upsert_group(&group)?;
            }
        }
        let updated = repo.list_groups(&scope, skind)?;
        Ok(updated.iter().map(|g| group_to_contract(kind, g)).collect())
    })
}

pub fn favorite_list(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
) -> Result<Vec<FavoriteRow>, Error> {
    favorite_list_ordered(db, owner_user_id, kind, false)
}

pub fn favorite_list_custom_order(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
) -> Result<Vec<FavoriteRow>, Error> {
    favorite_list_ordered(db, owner_user_id, kind, true)
}

fn favorite_list_ordered(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    custom_order: bool,
) -> Result<Vec<FavoriteRow>, Error> {
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        let repo = FavoritesRepo::new(store);
        let groups = repo.list_groups(&scope, skind)?;
        let mut rows: Vec<(FavoriteItemRecord, String)> = Vec::new();
        for group in groups {
            for item in repo.list_items(group.id)? {
                rows.push((item, group.name.clone()));
            }
        }
        if custom_order {
            rows.sort_by(|(a, _), (b, _)| {
                let ka = a.sort_order.unwrap_or(-a.id);
                let kb = b.sort_order.unwrap_or(-b.id);
                ka.cmp(&kb).then_with(|| a.id.cmp(&b.id))
            });
        } else {
            rows.sort_by_key(|(a, _)| a.id);
        }
        Ok(rows
            .into_iter()
            .map(|(item, group_name)| {
                FavoriteRow::new(
                    kind,
                    item.created_at,
                    item.entity_id,
                    item.group_id,
                    group_name,
                )
            })
            .collect())
    })
}

pub fn favorite_add(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    entity_id: String,
    group_id: i64,
) -> Result<i64, Error> {
    let entity_id = require_entity_id(entity_id)?;
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        visible_group(store, skind, &scope, group_id)?;
        let repo = FavoritesRepo::new(store);
        let existed = repo
            .list_items(group_id)?
            .iter()
            .any(|item| item.entity_id == entity_id);
        if existed {
            return Ok(0);
        }
        repo.add_item(group_id, &entity_id, &now_iso())?;
        Ok(1)
    })
}

pub fn favorite_remove(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    entity_id: String,
    group_id: i64,
) -> Result<i64, Error> {
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);
    let entity_id = normalize_text(entity_id);

    db.with_store(|store| {
        if visible_group(store, skind, &scope, group_id).is_err() {
            return Ok(0);
        }
        let repo = FavoritesRepo::new(store);
        let existed = repo
            .list_items(group_id)?
            .iter()
            .any(|item| item.entity_id == entity_id);
        if !existed {
            return Ok(0);
        }
        repo.remove_item(group_id, &entity_id)?;
        Ok(1)
    })
}

pub fn favorite_move(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    entity_id: String,
    source_group_id: i64,
    target_group_id: i64,
) -> Result<FavoriteMoveResult, Error> {
    let entity_id = require_entity_id(entity_id)?;
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        visible_group(store, skind, &scope, source_group_id)?;
        visible_group(store, skind, &scope, target_group_id)?;
        if source_group_id == target_group_id {
            return Ok(FavoriteMoveResult {
                removed: 0,
                added: 0,
            });
        }
        let repo = FavoritesRepo::new(store);
        let had_source = repo
            .list_items(source_group_id)?
            .iter()
            .any(|item| item.entity_id == entity_id);
        let had_target = repo
            .list_items(target_group_id)?
            .iter()
            .any(|item| item.entity_id == entity_id);
        if had_source {
            repo.remove_item(source_group_id, &entity_id)?;
        }
        let added = if !had_target {
            repo.add_item(target_group_id, &entity_id, &now_iso())?;
            1
        } else {
            0
        };
        Ok(FavoriteMoveResult {
            removed: i64::from(had_source),
            added,
        })
    })
}

pub fn favorite_reorder(
    db: &DatabaseService,
    owner_user_id: Option<&OwnerId>,
    kind: FavoriteEntityKind,
    group_id: i64,
    entity_ids: Vec<String>,
) -> Result<i64, Error> {
    let scope = scope_for(kind, owner_user_id);
    let skind = to_store_kind(kind);

    db.with_store(|store| {
        visible_group(store, skind, &scope, group_id)?;
        let repo = FavoritesRepo::new(store);
        let mut items = repo.list_items(group_id)?;
        let mut affected = 0i64;
        for (position, entity_id) in entity_ids.into_iter().enumerate() {
            let entity_id = normalize_text(entity_id);
            if let Some(item) = items.iter_mut().find(|item| item.entity_id == entity_id) {
                item.sort_order = Some(position as i64);
                repo.upsert_local(item)?;
                affected += 1;
            }
        }
        Ok(affected)
    })
}

/// Claims all shared/unassigned (`owner_scope == ""`) friend favorite groups for `owner_user_id`,
/// shifting their sort order after any existing groups owned by `owner_user_id`.
pub(crate) fn claim_unassigned_friend_groups(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<i64, Error> {
    let owner_scope = normalize_text(owner_user_id.as_str());
    if owner_scope.is_empty() {
        return Ok(0);
    }
    db.with_store(|store| {
        let all = all_groups_of_kind(store, FavoriteKind::Friend)?;
        let offset = all
            .iter()
            .filter(|g| g.owner_scope == owner_scope)
            .map(|g| g.sort_order)
            .max()
            .map_or(0, |m| m + 1);
        let repo = FavoritesRepo::new(store);
        let mut claimed = 0i64;
        for mut group in all {
            if group.owner_scope.is_empty() {
                group.owner_scope = owner_scope.clone();
                group.sort_order += offset;
                repo.upsert_group(&group)?;
                claimed += 1;
            }
        }
        Ok(claimed)
    })
}

fn duplicate_group_name() -> Error {
    Error::Custom("A local favorite group with this name already exists.".into())
}

fn require_group_name(name: &str) -> Result<String, Error> {
    let name = normalize_text(name);
    if name.is_empty() {
        return Err(Error::Custom(
            "Local favorite group name is required.".into(),
        ));
    }
    Ok(name)
}

fn require_entity_id(entity_id: String) -> Result<String, Error> {
    let entity_id = normalize_text(entity_id);
    if entity_id.is_empty() {
        return Err(Error::Custom("Favorite entity id is required.".into()));
    }
    Ok(entity_id)
}

#[cfg(test)]
mod tests;
