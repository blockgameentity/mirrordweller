use vrcx_0_store_fjall::{FjallStore, Partition};

use crate::migration::types::{
    Migration, PendingMigration, Preview, PreviewStatus, ProgressSink, Report,
};
use crate::{DatabaseService, Error};

const MIGRATION_VERSION_META_KEY: &[u8] = b"migration_version";

pub fn migration_version(db: &DatabaseService) -> Result<i64, Error> {
    db.with_store(|store| read_version(store))
}

fn read_version(store: &FjallStore) -> Result<i64, Error> {
    let Some(bytes) = store.get_bytes(Partition::Meta, MIGRATION_VERSION_META_KEY)? else {
        return Ok(0);
    };
    let Ok(arr) = bytes.as_slice().try_into() else {
        return Ok(0);
    };
    Ok(i64::from_be_bytes(arr))
}

fn write_version(store: &FjallStore, version: i64) -> Result<(), Error> {
    store.put_bytes(
        Partition::Meta,
        MIGRATION_VERSION_META_KEY,
        &version.to_be_bytes(),
    )?;
    Ok(())
}

fn pending_migrations(
    migrations: &[Migration],
    current_version: i64,
) -> impl Iterator<Item = &Migration> {
    migrations
        .iter()
        .filter(move |migration| migration.version > current_version)
}

fn target_version(migrations: &[Migration]) -> i64 {
    migrations
        .last()
        .map(|migration| migration.version)
        .unwrap_or(0)
}

pub fn preview(db: &DatabaseService, migrations: &[Migration]) -> Result<Preview, Error> {
    validate(migrations)?;
    let current_version = migration_version(db)?;
    let target_version = target_version(migrations);
    let pending: Vec<PendingMigration> = pending_migrations(migrations, current_version)
        .map(|migration| PendingMigration {
            version: migration.version,
            label: migration.label,
        })
        .collect();
    let status = if !pending.is_empty() {
        PreviewStatus::Pending
    } else if current_version > target_version {
        PreviewStatus::NewerSchema
    } else {
        PreviewStatus::Current
    };
    Ok(Preview {
        status,
        current_version,
        target_version,
        pending,
    })
}

pub fn run(
    db: &DatabaseService,
    migrations: &[Migration],
    sink: &dyn ProgressSink,
) -> Result<Report, Error> {
    validate(migrations)?;
    let from_version = migration_version(db)?;
    let target_version = target_version(migrations);
    if from_version > target_version {
        return Err(Error::Database(format!(
            "Database migration version {from_version} is newer than this build supports ({target_version})."
        )));
    }
    let pending: Vec<&Migration> = pending_migrations(migrations, from_version).collect();

    let total = pending.len();
    let mut applied = Vec::new();
    for (index, migration) in pending.into_iter().enumerate() {
        sink.on_start(migration.version, migration.label, index, total);
        apply(db, migration)?;
        applied.push(migration.version);
        sink.on_finish(migration.version);
    }
    Ok(Report {
        from_version,
        to_version: applied.last().copied().unwrap_or(from_version),
        applied,
    })
}

fn apply(db: &DatabaseService, migration: &Migration) -> Result<(), Error> {
    db.with_store(|store| {
        for (index, step) in migration.steps.iter().enumerate() {
            step.run(store).map_err(|error| {
                migration_failure(migration, &format!("failed at step {}", index + 1), error)
            })?;
        }
        if let Some(verify) = &migration.verify {
            verify.run(store).map_err(|error| {
                migration_failure(migration, "failed its verification step", error)
            })?;
        }
        write_version(store, migration.version).map_err(|error| {
            migration_failure(
                migration,
                "applied but failed to record its schema version",
                error,
            )
        })?;
        Ok(())
    })
}

fn migration_failure(migration: &Migration, detail: &str, error: Error) -> Error {
    Error::database_with_context(
        format!(
            "Migration {} ({}) {detail}",
            migration.version, migration.label
        ),
        error,
    )
}

fn validate(migrations: &[Migration]) -> Result<(), Error> {
    if let Some(first) = migrations.first() {
        if first.version < 1 {
            return Err(Error::Database(format!(
                "Migration versions must start at 1, found {}",
                first.version
            )));
        }
    }
    for pair in migrations.windows(2) {
        if pair[1].version <= pair[0].version {
            return Err(Error::Database(format!(
                "Migration list must be strictly ascending: {} follows {}",
                pair[1].version, pair[0].version
            )));
        }
    }
    Ok(())
}
