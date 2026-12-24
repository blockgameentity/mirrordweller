use vrcx_0_store_fjall::repos::ConfigRepo;
use vrcx_0_store_fjall::Partition;

use crate::database::DatabaseService;
use crate::Error;

use super::obfuscation::{decode_config_value, encode_config_value};
use super::types::{resolve_config_key, ConfigMutation, ConfigReadEntry, ConfigWriteEntry};

pub fn config_apply_mutations(
    db: &DatabaseService,
    mutations: &[ConfigMutation],
) -> Result<(), Error> {
    db.with_store(|store| {
        let mut batch = store.batch();
        for mutation in mutations {
            let key = resolve_config_key(&mutation.key);
            match mutation.value.as_deref() {
                Some(value) => {
                    let encoded = encode_config_value(&key, value);
                    batch.put_typed(Partition::Config, key.as_bytes(), &encoded)?;
                }
                None => {
                    batch.delete(Partition::Config, key.as_bytes())?;
                }
            }
        }
        batch.commit()?;
        Ok(())
    })?;
    db.bump_config_generation();
    Ok(())
}

pub fn config_set_values(
    db: &DatabaseService,
    entries: Vec<ConfigWriteEntry>,
) -> Result<(), Error> {
    db.with_store(|store| {
        let mut batch = store.batch();
        for entry in &entries {
            let key = resolve_config_key(&entry.key);
            let encoded = encode_config_value(&key, &entry.value);
            batch.put_typed(Partition::Config, key.as_bytes(), &encoded)?;
        }
        batch.commit()?;
        Ok(())
    })?;
    db.bump_config_generation();
    Ok(())
}

pub fn config_list_values(db: &DatabaseService) -> Result<Vec<ConfigReadEntry>, Error> {
    db.with_store(|store| {
        let entries = ConfigRepo::new(store).list()?;
        Ok(entries
            .into_iter()
            .map(|entry| {
                let value = decode_config_value(&entry.key, entry.value);
                ConfigReadEntry {
                    key: entry.key,
                    value,
                }
            })
            .collect())
    })
}

pub fn config_remove_value(db: &DatabaseService, key: String) -> Result<i64, Error> {
    let key = resolve_config_key(&key);
    let removed = db.with_store(|store| {
        let existed = store.contains_bytes(Partition::Config, key.as_bytes())?;
        if existed {
            ConfigRepo::new(store).delete(&key)?;
        }
        Ok(i64::from(existed))
    })?;
    db.bump_config_generation();
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn every_config_write_path_advances_the_config_generation() {
        let path = std::env::temp_dir().join(format!(
            "vrcx-0-config-generation-{}-{}.sqlite3",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let db = DatabaseService::new(&path).unwrap();
        let mut seen = db.config_generation();
        let mut expect_advanced = |db: &DatabaseService| {
            let generation = db.config_generation();
            assert!(generation > seen);
            seen = generation;
        };

        super::super::repository::set_string(&db, "themeA", "a").unwrap();
        expect_advanced(&db);
        super::super::repository::remove(&db, "themeA").unwrap();
        expect_advanced(&db);
        config_apply_mutations(&db, &[ConfigMutation::set("themeB", "b")]).unwrap();
        expect_advanced(&db);
        config_remove_value(&db, "themeB".into()).unwrap();
        expect_advanced(&db);

        drop(db);
        let _ = fs::remove_dir_all(path.with_extension("fjall"));
    }

    #[test]
    fn applies_set_and_remove_mutations_in_one_write_transaction() {
        let path = std::env::temp_dir().join(format!(
            "vrcx-0-config-mutations-{}-{}.sqlite3",
            std::process::id(),
            NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let db = DatabaseService::new(&path).unwrap();
        super::super::repository::set_string(&db, "themeA", "old").unwrap();
        super::super::repository::set_string(&db, "themeB", "remove").unwrap();

        config_apply_mutations(
            &db,
            &[
                ConfigMutation::set("themeA", "new"),
                ConfigMutation::remove("themeB"),
                ConfigMutation::set("themeC", "created"),
            ],
        )
        .unwrap();

        assert_eq!(
            super::super::repository::get_string(&db, "themeA", "").unwrap(),
            "new"
        );
        assert_eq!(
            super::super::repository::get_raw(&db, "themeB").unwrap(),
            None
        );
        assert_eq!(
            super::super::repository::get_string(&db, "themeC", "").unwrap(),
            "created"
        );
        drop(db);
        let _ = fs::remove_dir_all(path.with_extension("fjall"));
    }
}
