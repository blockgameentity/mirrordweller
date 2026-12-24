pub(crate) use vrcx_0_core::OwnerId;
#[cfg(test)]
use vrcx_0_store_fjall::Partition;

#[cfg(test)]
use crate::common::normalize_text;
#[cfg(test)]
use crate::database::DatabaseService;
#[cfg(test)]
use crate::Error;

#[cfg(test)]
const OWNER_KEY_PREFIX: &str = "owner_row_id:";
#[cfg(test)]
const NEXT_OWNER_ID_KEY: &[u8] = b"owners_next_id";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct OwnerRowId(i64);

impl OwnerRowId {
    #[cfg(test)]
    pub(crate) const UNASSIGNED: Self = Self(0);

    #[allow(dead_code)]
    pub(crate) fn from_value(value: i64) -> Self {
        Self(value)
    }
}

#[cfg(test)]
pub(crate) fn owner_id_get(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<Option<OwnerRowId>, Error> {
    let normalized = normalize_text(owner_user_id.as_str());
    if normalized.is_empty() {
        return Ok(None);
    }
    let key = format!("{OWNER_KEY_PREFIX}{normalized}");
    db.with_store(|store| {
        Ok(store
            .get_bytes(Partition::Meta, key.as_bytes())?
            .and_then(|bytes| bytes.as_slice().try_into().ok())
            .map(i64::from_be_bytes)
            .map(OwnerRowId))
    })
}

#[cfg(test)]
pub(crate) fn owner_id_get_or_insert(
    db: &DatabaseService,
    owner_user_id: &OwnerId,
) -> Result<OwnerRowId, Error> {
    let normalized = normalize_text(owner_user_id.as_str());
    if normalized.is_empty() {
        return Ok(OwnerRowId::UNASSIGNED);
    }
    let key = format!("{OWNER_KEY_PREFIX}{normalized}");
    db.with_store(|store| {
        if let Some(existing) = store
            .get_bytes(Partition::Meta, key.as_bytes())?
            .and_then(|bytes| bytes.as_slice().try_into().ok())
            .map(i64::from_be_bytes)
        {
            return Ok(OwnerRowId(existing));
        }
        let next = store
            .get_bytes(Partition::Meta, NEXT_OWNER_ID_KEY)?
            .and_then(|bytes| bytes.as_slice().try_into().ok())
            .map(i64::from_be_bytes)
            .unwrap_or(1);
        let mut batch = store.batch();
        batch.put_bytes(Partition::Meta, key.into_bytes(), &next.to_be_bytes())?;
        batch.put_bytes(
            Partition::Meta,
            NEXT_OWNER_ID_KEY.to_vec(),
            &(next + 1).to_be_bytes(),
        )?;
        batch.commit()?;
        Ok(OwnerRowId(next))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db(name: &str) -> DatabaseService {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vrcx-0-owner-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        DatabaseService::new(&dir.join("VRCX-0.sqlite3")).unwrap()
    }

    #[test]
    fn owner_dictionary_is_idempotent_and_read_does_not_insert() {
        let db = test_db("dictionary");

        let missing = OwnerId::new("usr_missing");
        assert_eq!(owner_id_get(&db, &missing).unwrap(), None);
        let first = owner_id_get_or_insert(&db, &OwnerId::new(" usr_owner ")).unwrap();
        let second = owner_id_get_or_insert(&db, &OwnerId::new("usr_owner")).unwrap();

        assert!(first > OwnerRowId::UNASSIGNED);
        assert_eq!(first, second);
        assert_eq!(owner_id_get(&db, &missing).unwrap(), None);
    }
}
