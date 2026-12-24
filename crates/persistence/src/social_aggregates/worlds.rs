use crate::database::DatabaseService;
use crate::favorites;
use crate::ownership::OwnerId;
use crate::Error;
use vrcx_0_core::FavoriteEntityKind;

use super::caveats::favorite_local_caveats;
use super::types::{FavoriteAction, FavoriteLocalInput, FavoriteOutput};

pub fn favorite_local(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    input: FavoriteLocalInput,
) -> Result<FavoriteOutput, Error> {
    let kind = input.kind;
    let entity_id = input.entity_id.trim().to_string();
    let group = input.group.trim().to_string();
    let action = input.action;
    let expected_prefix = kind.entity_id_prefix();
    if entity_id.is_empty() {
        return Err(Error::InvalidData("favorite requires entity_id".into()));
    }
    if !entity_id.starts_with(expected_prefix) {
        return Err(Error::InvalidData(format!(
            "favorite {} entity_id must start with {expected_prefix}",
            kind.as_str()
        )));
    }
    if group.is_empty() {
        return Err(Error::InvalidData("favorite requires group".into()));
    }
    let affected_rows = if input.dry_run {
        0
    } else {
        apply_favorite_action(action, db, owner_user_id, kind, &entity_id, &group)?
    };
    Ok(FavoriteOutput {
        kind,
        entity_id,
        group,
        action,
        dry_run: input.dry_run,
        affected_rows,
        caveats: favorite_local_caveats(),
    })
}

fn apply_favorite_action(
    action: FavoriteAction,
    db: &DatabaseService,
    owner_user_id: &OwnerId,
    kind: FavoriteEntityKind,
    entity_id: &str,
    group: &str,
) -> Result<i64, Error> {
    let existing = favorites::favorite_group_list(db, Some(owner_user_id), kind)?
        .into_iter()
        .find(|candidate| candidate.name == group);
    match action {
        FavoriteAction::Add => {
            let group = match existing {
                Some(group) => group,
                None => favorites::favorite_group_create(db, Some(owner_user_id), kind, group)?,
            };
            favorites::favorite_add(
                db,
                Some(owner_user_id),
                kind,
                entity_id.to_string(),
                group.id,
            )
        }
        FavoriteAction::Remove => match existing {
            Some(group) => favorites::favorite_remove(
                db,
                Some(owner_user_id),
                kind,
                entity_id.to_string(),
                group.id,
            ),
            None => Ok(0),
        },
    }
}
