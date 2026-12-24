use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::Result;
use vrcx_0_persistence::data_dir_migration::{
    cleanup_interrupted_data_dir_migration, ensure_migrated_database_present,
    finalize_data_dir_migration, read_pending_data_dir_migration,
    record_data_dir_migration_database_open_failure, DataDirMigrationFinalizeOutcome,
    DataDirMigrationJournalPhase, PendingDataDirMigration,
};
use vrcx_0_persistence::legacy_migration::{
    consume_pending_legacy_migration, LegacyMigrationPaths,
};
use vrcx_0_persistence::legacy_vrcx::{LegacyVrcxMigrationStatus, LegacyVrcxSource};
use vrcx_0_persistence::profile_backup::{
    cleanup_profile_backup_artifacts, consume_pending_profile_restore, ProfileRestoreFailureCode,
};
use vrcx_0_persistence::storage::StorageService;
use vrcx_0_persistence::DatabaseService;
use vrcx_0_platform::app_paths::{
    app_data_paths_match, commit_app_data_dir_pointer, AppDataDirResolution, AppDataDirSource,
    AppPaths,
};

pub(super) struct PreparedDataDirMigration {
    pub(super) journal: PendingDataDirMigration,
    pub(super) outcome: DataDirMigrationFinalizeOutcome,
}

pub(super) struct OpenedProfile {
    pub(super) storage: Arc<StorageService>,
    pub(super) db: Arc<DatabaseService>,
    pub(super) legacy_vrcx_source: Option<LegacyVrcxSource>,
    pub(super) legacy_vrcx_migration_status: LegacyVrcxMigrationStatus,
}

fn set_active_data_dir(resolution: &mut AppDataDirResolution, path: PathBuf) {
    resolution.current_dir = path.clone();
    if app_data_paths_match(&path, &resolution.default_dir) {
        resolution.persisted_dir = None;
        resolution.source = AppDataDirSource::Default;
    } else {
        resolution.persisted_dir = Some(path);
        resolution.source = AppDataDirSource::Persisted;
    }
}

pub(super) fn prepare_data_dir_migration_startup(
    resolution: &mut AppDataDirResolution,
) -> Result<Option<PreparedDataDirMigration>> {
    if resolution.source == AppDataDirSource::Cli {
        return Ok(None);
    }
    let Some(journal) = read_pending_data_dir_migration(&resolution.default_dir)? else {
        return Ok(None);
    };
    match journal.phase {
        DataDirMigrationJournalPhase::Copying => {
            if !app_data_paths_match(&resolution.current_dir, Path::new(&journal.source_dir)) {
                return Err(vrcx_0_application_core::Error::Custom(format!(
                    "Interrupted data directory migration does not match the active directory: {}",
                    resolution.current_dir.display()
                ))
                .into());
            }
            cleanup_interrupted_data_dir_migration(&resolution.default_dir, &journal)?;
            Ok(None)
        }
        DataDirMigrationJournalPhase::Switched => {
            let source_dir = PathBuf::from(&journal.source_dir);
            let target_dir = PathBuf::from(&journal.target_dir).canonicalize()?;
            if app_data_paths_match(&resolution.current_dir, &source_dir) {
                commit_app_data_dir_pointer(&resolution.default_dir, &target_dir)?;
                set_active_data_dir(resolution, target_dir);
            } else if !app_data_paths_match(&resolution.current_dir, &target_dir) {
                return Err(vrcx_0_application_core::Error::Custom(format!(
                    "Pending data directory migration does not match the active directory: {}",
                    resolution.current_dir.display()
                ))
                .into());
            }
            let outcome = finalize_data_dir_migration(&resolution.default_dir, &journal)?;
            Ok(Some(PreparedDataDirMigration { journal, outcome }))
        }
    }
}

fn open_profile(paths: &AppPaths) -> Result<OpenedProfile> {
    let migration_paths = LegacyMigrationPaths::from_app_data(paths.app_data.clone());
    consume_pending_legacy_migration(&migration_paths)?;
    let pending_profile_restore = consume_pending_profile_restore(&paths.app_data, &paths.db_file)?;
    if let Err(error) = cleanup_profile_backup_artifacts(&paths.app_data) {
        tracing::warn!(error = %error, "failed to clean up profile backup artifacts");
    }
    let legacy_vrcx_discovery = vrcx_0_persistence::legacy_vrcx::discover_legacy_vrcx_migration(
        &paths.db_file,
        &paths.config_file,
    );
    let legacy_vrcx_source = legacy_vrcx_discovery.importable_source;
    let legacy_vrcx_migration_status = legacy_vrcx_discovery.status;
    let storage = Arc::new(StorageService::new(&paths.config_file)?);
    let db = match DatabaseService::new(&paths.db_file) {
        Ok(db) => {
            if let Some(pending) = pending_profile_restore {
                if let Err(error) = pending.finalize() {
                    tracing::warn!(
                        error = %error,
                        "failed to finalize profile restore; journal remains for the next start"
                    );
                }
            }
            db
        }
        Err(error) => {
            let Some(pending) = pending_profile_restore else {
                return Err(error.into());
            };
            pending.rollback(ProfileRestoreFailureCode::DatabaseOpenFailed)?;
            DatabaseService::new(&paths.db_file)?
        }
    };
    Ok(OpenedProfile {
        storage,
        db: Arc::new(db),
        legacy_vrcx_source,
        legacy_vrcx_migration_status,
    })
}

pub(super) fn open_startup_profile(
    paths: &AppPaths,
    prepared_migration: Option<&PreparedDataDirMigration>,
) -> Result<OpenedProfile> {
    if prepared_migration.is_some() {
        ensure_migrated_database_present(&paths.app_data)?;
    }
    open_profile(paths)
}

pub(super) fn rollback_failed_data_dir_migration_startup(
    resolution: &mut AppDataDirResolution,
    prepared: &PreparedDataDirMigration,
) -> Result<()> {
    let source_dir = PathBuf::from(&prepared.journal.source_dir).canonicalize()?;
    commit_app_data_dir_pointer(&resolution.default_dir, &source_dir)?;
    record_data_dir_migration_database_open_failure(&resolution.default_dir, &prepared.journal)?;
    set_active_data_dir(resolution, source_dir);
    Ok(())
}
