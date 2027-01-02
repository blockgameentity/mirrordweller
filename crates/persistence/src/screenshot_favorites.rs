use sha2::{Digest, Sha256};
use vrcx_0_store_fjall::repos::{
    ScreenshotFavoriteRecord as StoredRecord, ScreenshotFavoritesRepo,
};
use vrcx_0_store_fjall::{FjallStore, Partition};

use crate::common::now_iso;
use crate::database::DatabaseService;
use crate::Error;

const FAV_ID_PREFIX: &str = "screenshot_fav_id:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenshotFavoriteRecord {
    pub id: i64,
    pub path: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub created_at: String,
}

fn id_meta_key(path: &str) -> String {
    format!("{FAV_ID_PREFIX}{path}")
}

fn deterministic_id(path: &str) -> i64 {
    let digest = Sha256::digest(path.as_bytes());
    let raw = u64::from_be_bytes(digest[..8].try_into().unwrap_or([0; 8]));
    ((raw & 0x7FFF_FFFF_FFFF_FFFF) as i64).max(1)
}

fn load_id(store: &FjallStore, path: &str) -> Result<i64, Error> {
    if let Some(bytes) = store.get_bytes(Partition::Meta, id_meta_key(path).as_bytes())? {
        if let Ok(arr) = bytes.as_slice().try_into() {
            return Ok(i64::from_be_bytes(arr));
        }
    }
    Ok(deterministic_id(path))
}

fn save_id(store: &FjallStore, path: &str, id: i64) -> Result<(), Error> {
    store.put_bytes(
        Partition::Meta,
        id_meta_key(path).as_bytes(),
        &id.to_be_bytes(),
    )?;
    Ok(())
}

fn to_output(store: &FjallStore, rec: StoredRecord) -> Result<ScreenshotFavoriteRecord, Error> {
    let id = load_id(store, &rec.path)?;
    Ok(ScreenshotFavoriteRecord {
        id,
        path: rec.path,
        size_bytes: rec.size_bytes,
        sha256: rec.sha256,
        created_at: rec.created_at,
    })
}

pub fn list_screenshot_favorites(
    db: &DatabaseService,
) -> Result<Vec<ScreenshotFavoriteRecord>, Error> {
    db.with_store(|store| {
        let mut out = Vec::new();
        for rec in ScreenshotFavoritesRepo::new(store).list()? {
            out.push(to_output(store, rec)?);
        }
        out.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(out)
    })
}

pub fn get_screenshot_favorite(
    db: &DatabaseService,
    path: &str,
) -> Result<Option<ScreenshotFavoriteRecord>, Error> {
    db.with_store(
        |store| match ScreenshotFavoritesRepo::new(store).get(path)? {
            Some(rec) => Ok(Some(to_output(store, rec)?)),
            None => Ok(None),
        },
    )
}

pub fn add_screenshot_favorite(
    db: &DatabaseService,
    path: &str,
    size_bytes: i64,
    sha256: &str,
) -> Result<(), Error> {
    db.with_store(|store| {
        let repo = ScreenshotFavoritesRepo::new(store);
        let created_at = match repo.get(path)? {
            Some(existing) => existing.created_at,
            None => now_iso(),
        };
        let id = load_id(store, path)?;
        save_id(store, path, id)?;
        repo.upsert(&StoredRecord {
            path: path.to_string(),
            size_bytes,
            sha256: sha256.to_string(),
            created_at,
        })?;
        Ok(())
    })
}

pub fn update_screenshot_favorite_file(
    db: &DatabaseService,
    id: i64,
    path: &str,
    size_bytes: i64,
    sha256: &str,
) -> Result<(), Error> {
    db.with_store(|store| {
        let repo = ScreenshotFavoritesRepo::new(store);
        let mut matched: Option<StoredRecord> = None;
        for rec in repo.list()? {
            if load_id(store, &rec.path)? == id {
                matched = Some(rec);
                break;
            }
        }
        let Some(old) = matched else {
            return Ok(());
        };
        if old.path != path {
            repo.remove(&old.path)?;
            store.delete_bytes(Partition::Meta, id_meta_key(&old.path).as_bytes())?;
        }
        save_id(store, path, id)?;
        repo.upsert(&StoredRecord {
            path: path.to_string(),
            size_bytes,
            sha256: sha256.to_string(),
            created_at: old.created_at,
        })?;
        Ok(())
    })
}

pub fn remove_screenshot_favorite(db: &DatabaseService, path: &str) -> Result<(), Error> {
    db.with_store(|store| {
        ScreenshotFavoritesRepo::new(store).remove(path)?;
        store.delete_bytes(Partition::Meta, id_meta_key(path).as_bytes())?;
        Ok(())
    })
}

#[cfg(test)]
mod tests;
