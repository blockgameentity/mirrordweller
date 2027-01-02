use vrcx_0_contracts::{SavedGroupCollection, SavedGroupFavoritesSnapshot};
use vrcx_0_core::OwnerId;
use vrcx_0_store_fjall::{FavoritesRepo, SavedGroupCollectionRecord};

use crate::common::{normalize_text, now_iso};
use crate::{DatabaseService, Error};

pub fn snapshot(
    db: &DatabaseService,
    owner: &OwnerId,
) -> Result<SavedGroupFavoritesSnapshot, Error> {
    let owner_scope = normalize_text(owner.as_str());
    if owner_scope.is_empty() {
        return Ok(SavedGroupFavoritesSnapshot::default());
    }
    db.with_store(|store| {
        let collections = FavoritesRepo::new(store)
            .list_saved_group_collections(&owner_scope)?
            .into_iter()
            .map(|c| SavedGroupCollection {
                id: c.id,
                name: c.name,
                group_ids: normalize_group_ids(c.group_ids),
                created_at: c.created_at,
            })
            .collect();
        Ok(SavedGroupFavoritesSnapshot { collections })
    })
}

pub fn create_collection(
    db: &DatabaseService,
    owner: &OwnerId,
    collection_id: &str,
    name: &str,
) -> Result<i64, Error> {
    let owner_scope = normalize_text(owner.as_str());
    let record = SavedGroupCollectionRecord {
        id: normalize_text(collection_id),
        owner_scope,
        name: normalize_text(name),
        group_ids: Vec::new(),
        created_at: now_iso(),
    };
    db.with_store(|store| {
        FavoritesRepo::new(store).upsert_saved_group_collection(&record)?;
        Ok(1)
    })
}

pub fn delete_collection(
    db: &DatabaseService,
    owner: &OwnerId,
    collection_id: &str,
) -> Result<i64, Error> {
    let owner_scope = normalize_text(owner.as_str());
    let id = normalize_text(collection_id);
    db.with_store(|store| {
        let repo = FavoritesRepo::new(store);
        let existed = repo
            .list_saved_group_collections(&owner_scope)?
            .iter()
            .any(|c| c.id == id);
        if existed {
            repo.delete_saved_group_collection(&owner_scope, &id)?;
            Ok(1)
        } else {
            Ok(0)
        }
    })
}

pub fn add_group(
    db: &DatabaseService,
    owner: &OwnerId,
    collection_id: &str,
    group_id: &str,
) -> Result<i64, Error> {
    let owner_scope = normalize_text(owner.as_str());
    let collection_id = normalize_text(collection_id);
    let group_id = normalize_text(group_id);
    db.with_store(|store| {
        let repo = FavoritesRepo::new(store);
        let collections = repo.list_saved_group_collections(&owner_scope)?;
        let mut target = None;
        for col in collections {
            let group_ids = normalize_group_ids(col.group_ids.clone());
            if group_ids.iter().any(|candidate| candidate == &group_id) {
                return Err(Error::Custom("Group is already saved.".into()));
            }
            if col.id == collection_id {
                target = Some(SavedGroupCollectionRecord { group_ids, ..col });
            }
        }
        let Some(mut target) = target else {
            return Err(Error::Custom(
                "Saved group collection was not found.".into(),
            ));
        };
        target.group_ids.push(group_id);
        repo.upsert_saved_group_collection(&target)?;
        Ok(1)
    })
}

pub fn remove_group(db: &DatabaseService, owner: &OwnerId, group_id: &str) -> Result<i64, Error> {
    let owner_scope = normalize_text(owner.as_str());
    let group_id = normalize_text(group_id);
    db.with_store(|store| {
        let repo = FavoritesRepo::new(store);
        for mut col in repo.list_saved_group_collections(&owner_scope)? {
            let mut group_ids = normalize_group_ids(col.group_ids);
            let original_len = group_ids.len();
            group_ids.retain(|candidate| candidate != &group_id);
            if group_ids.len() == original_len {
                continue;
            }
            col.group_ids = group_ids;
            repo.upsert_saved_group_collection(&col)?;
            return Ok(1);
        }
        Ok(0)
    })
}

fn normalize_group_ids(values: Vec<String>) -> Vec<String> {
    let mut group_ids = Vec::new();
    for group_id in values {
        let group_id = normalize_text(&group_id);
        if group_id.starts_with("grp_") && !group_ids.contains(&group_id) {
            group_ids.push(group_id);
        }
    }
    group_ids
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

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
            let path =
                std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn test_db(name: &str) -> (TestDir, DatabaseService) {
        let dir = TestDir::new(name);
        let db = DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap();
        (dir, db)
    }

    #[test]
    fn one_table_crud_is_owner_scoped_and_keeps_groups_unique() {
        let (_dir, db) = test_db("saved-group-favorites");
        let owner_a = OwnerId::new("usr_owner_a");
        let owner_b = OwnerId::new("usr_owner_b");

        create_collection(&db, &owner_a, "collection-a", "常用").unwrap();
        create_collection(&db, &owner_a, "collection-b", "活动").unwrap();
        create_collection(&db, &owner_b, "collection-c", "常用").unwrap();
        add_group(&db, &owner_a, "collection-a", "grp_one").unwrap();

        assert!(add_group(&db, &owner_a, "collection-b", "grp_one").is_err());
        assert_eq!(
            snapshot(&db, &owner_a).unwrap().collections[0].group_ids,
            vec!["grp_one"]
        );
        assert!(snapshot(&db, &owner_b).unwrap().collections[0]
            .group_ids
            .is_empty());

        remove_group(&db, &owner_a, "grp_one").unwrap();
        assert!(snapshot(&db, &owner_a).unwrap().collections[0]
            .group_ids
            .is_empty());

        add_group(&db, &owner_a, "collection-b", "grp_two").unwrap();
        delete_collection(&db, &owner_a, "collection-b").unwrap();
        assert_eq!(snapshot(&db, &owner_a).unwrap().collections.len(), 1);
    }
}
