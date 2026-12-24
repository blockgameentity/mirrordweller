//! Backup, restore, folder moves, upgrades and cache cleaning on real files, in
//! a sandbox. They call what the dialogs call.

use std::fs;
use std::path::{Path, PathBuf};

use vrcx_0_application::profile::{
    DataDirMigrationMode, DatabaseUpgradePreflightStatus, DatabaseUpgradeRunStatus,
};
use vrcx_0_host_desktop::{asset_bundle_cache, vrchat_paths};
use vrcx_0_runtime_host_desktop::DesktopRuntimeHostState;

use super::sandbox::{close, get, isolated, open, put};

const KEY: &str = "config:vrcx_sandboxprobe";
const STAGED_DATABASE: &str = "VRCX-0.sqlite3";
const DATABASE_DIR: &str = "VRCX-0.fjall";

fn data_folder(host: &DesktopRuntimeHostState) -> PathBuf {
    host.app_data_path().to_path_buf()
}

/// Writes a backup of a profile holding "before", then changes it to "after".
fn backed_up(host: &DesktopRuntimeHostState, root: &Path, rt: &tokio::runtime::Runtime) -> PathBuf {
    // A new profile gets its schema version from the upgrade every start runs.
    rt.block_on(host.database_upgrade().run()).expect("upgrade");
    put(host, KEY, "before");
    let file = root.join("probe.vrcx0backup");
    host.register_host_file_access(&file);
    let outcome = host
        .profile_backup()
        .run_manual(file.to_string_lossy().into_owned())
        .expect("backup");
    assert!(outcome.accepted, "{outcome:?}");
    for _ in 0..200 {
        if file.is_file() && host.profile_backup().current_status().kind.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let status = host.profile_backup().current_status();
    assert!(file.is_file() && status.error.is_none(), "no backup written: {status:?}");
    put(host, KEY, "after");
    file
}

fn request_restore(host: &DesktopRuntimeHostState, file: &Path) {
    let outcome = host
        .profile_backup()
        .validate_restore(file.to_string_lossy().into_owned())
        .expect("validate");
    let validation = outcome.validation.expect("a valid backup");
    let request = host
        .profile_backup()
        .request_restore(validation.staged_sha256);
    assert!(request.restart_required);
}

#[test]
fn a_backup_restores_what_it_held() {
    isolated("real_tests::a_backup_restores_what_it_held", |root, rt| {
        let host = open(root, rt).expect("host");
        let file = backed_up(&host, root, rt);
        request_restore(&host, &file);
        assert_eq!(get(&host, KEY).as_deref(), Some("after"), "replaced too early");
        close(host, rt);

        let host = open(root, rt).expect("host");
        assert_eq!(get(&host, KEY).as_deref(), Some("before"));
        assert!(host.profile_backup().restore_rollback_state().is_ok());
        close(host, rt);
    });
}

#[test]
fn a_damaged_backup_changes_nothing() {
    isolated("real_tests::a_damaged_backup_changes_nothing", |root, rt| {
        let host = open(root, rt).expect("host");
        let file = backed_up(&host, root, rt);
        let bytes = fs::read(&file).expect("backup");
        fs::write(&file, &bytes[..bytes.len() / 2]).expect("truncate");
        let outcome = host
            .profile_backup()
            .validate_restore(file.to_string_lossy().into_owned())
            .expect("validate");
        assert!(outcome.validation.is_none());
        close(host, rt);

        let host = open(root, rt).expect("host");
        assert_eq!(get(&host, KEY).as_deref(), Some("after"));
        close(host, rt);
    });
}

#[test]
fn a_restore_damaged_before_the_restart_keeps_the_profile() {
    isolated(
        "real_tests::a_restore_damaged_before_the_restart_keeps_the_profile",
        |root, rt| {
            let host = open(root, rt).expect("host");
            let file = backed_up(&host, root, rt);
            request_restore(&host, &file);
            let staged = data_folder(&host).join(".restore-pending").join(STAGED_DATABASE);
            assert!(staged.is_file());
            fs::write(&staged, b"not a database").expect("damage");
            close(host, rt);

            let host = open(root, rt).expect("host");
            assert_eq!(get(&host, KEY).as_deref(), Some("after"));
            close(host, rt);
        },
    );
}

/// Moves the profile to `target` and reopens, as the restart does.
fn move_to(
    host: DesktopRuntimeHostState,
    target: &Path,
    root: &Path,
    rt: &tokio::runtime::Runtime,
) -> DesktopRuntimeHostState {
    let outcome = host
        .data_dir()
        .request_migration(
            target.to_string_lossy().into_owned(),
            DataDirMigrationMode::Migrate,
        )
        .expect("migration");
    println!("migration: {outcome:?}");
    close(host, rt);
    open(root, rt).expect("host after moving")
}

#[test]
fn the_data_folder_moves_and_the_default_comes_back() {
    isolated(
        "real_tests::the_data_folder_moves_and_the_default_comes_back",
        |root, rt| {
            let host = open(root, rt).expect("host");
            let default = data_folder(&host);
            put(&host, KEY, "at home");
            let target = root.join("moved");

            let host = move_to(host, &target, root, rt);
            assert_eq!(data_folder(&host), target);
            assert_eq!(get(&host, KEY).as_deref(), Some("at home"));
            // The old copy stays until the cleanup is confirmed.
            assert!(default.join(DATABASE_DIR).is_dir());
            put(&host, KEY, "written while away");
            // Keeping the old copy does not free its folder: it has to be
            // cleaned before the profile can go back there.
            host.data_dir().dismiss_cleanup().expect("dismiss");
            let refused = host
                .data_dir()
                .request_migration(
                    default.to_string_lossy().into_owned(),
                    DataDirMigrationMode::Migrate,
                )
                .expect("answer");
            assert!(!refused.accepted, "{refused:?}");
            host.data_dir().cleanup_migrated_data().expect("cleanup");
            assert!(!default.join(DATABASE_DIR).exists());
            assert!(target.join(DATABASE_DIR).is_dir());

            let host = move_to(host, &default, root, rt);
            assert_eq!(data_folder(&host), default);
            assert_eq!(get(&host, KEY).as_deref(), Some("written while away"));
            close(host, rt);
        },
    );
}

#[test]
fn a_move_whose_copy_is_damaged_falls_back_to_the_original() {
    isolated(
        "real_tests::a_move_whose_copy_is_damaged_falls_back_to_the_original",
        |root, rt| {
            let host = open(root, rt).expect("host");
            let original = data_folder(&host);
            put(&host, KEY, "original");
            let target = root.join("damaged");
            host.data_dir()
                .request_migration(
                    target.to_string_lossy().into_owned(),
                    DataDirMigrationMode::Migrate,
                )
                .expect("migration");
            let moved_db = target.join(DATABASE_DIR);
            assert!(moved_db.is_dir());
            fs::remove_dir_all(&moved_db).expect("clear moved store");
            fs::write(&moved_db, b"not a database").expect("damage");
            close(host, rt);

            // The first start may only undo the switch and ask for another.
            let host = open(root, rt).or_else(|error| {
                println!("first start: {error}");
                open(root, rt)
            });
            let host = host.expect("host");
            assert_eq!(data_folder(&host), original);
            assert_eq!(get(&host, KEY).as_deref(), Some("original"));
            close(host, rt);
        },
    );
}

fn set_schema(host: &DesktopRuntimeHostState, version: i64) {
    put(
        host,
        &format!("config:{}", "vrcx_0_databaseversion"),
        &version.to_string(),
    );
}

#[test]
fn an_old_schema_upgrades_and_keeps_its_data() {
    isolated(
        "real_tests::an_old_schema_upgrades_and_keeps_its_data",
        |root, rt| {
            let host = open(root, rt).expect("host");
            put(&host, KEY, "kept");
            set_schema(&host, 15);
            let upgrade = host.database_upgrade();
            let before = rt.block_on(upgrade.preflight()).expect("preflight");
            assert_eq!(before.status, DatabaseUpgradePreflightStatus::UpgradeRequired);
            assert_eq!(before.from_version, 15);
            let done = rt.block_on(upgrade.run()).expect("run");
            assert_eq!(done.status, DatabaseUpgradeRunStatus::Upgraded, "{done:?}");
            assert_eq!(get(&host, KEY).as_deref(), Some("kept"));
            close(host, rt);

            let host = open(root, rt).expect("host");
            let after = rt.block_on(host.database_upgrade().preflight()).expect("preflight");
            assert_eq!(after.status, DatabaseUpgradePreflightStatus::Current);
            assert_eq!(get(&host, KEY).as_deref(), Some("kept"));
            close(host, rt);
        },
    );
}

#[test]
fn an_upgrade_that_cannot_copy_leaves_the_old_database() {
    isolated(
        "real_tests::an_upgrade_that_cannot_copy_leaves_the_old_database",
        |root, rt| {
            let host = open(root, rt).expect("host");
            put(&host, KEY, "kept");
            set_schema(&host, 15);
            // A file where the work folder belongs stops the upgrade midway.
            let work = data_folder(&host).join("db-upgrade");
            if work.is_dir() {
                fs::remove_dir_all(&work).expect("clear");
            }
            fs::write(&work, b"in the way").expect("block");
            let upgrade = host.database_upgrade();
            let done = rt.block_on(upgrade.run()).expect("run");
            assert_eq!(done.status, DatabaseUpgradeRunStatus::Failed, "{done:?}");
            assert_eq!(get(&host, KEY).as_deref(), Some("kept"));
            let after = rt.block_on(upgrade.preflight()).expect("preflight");
            assert_ne!(after.status, DatabaseUpgradePreflightStatus::Current);
            close(host, rt);
        },
    );
}

#[test]
fn cleaning_the_cache_touches_only_the_cache_folder() {
    isolated(
        "real_tests::cleaning_the_cache_touches_only_the_cache_folder",
        |root, _rt| {
            let steam = root.join("home/.local/share/Steam");
            fs::create_dir_all(steam.join("config")).expect("steam");
            fs::write(steam.join("config/libraryfolders.vdf"), "\"libraryfolders\"\n{\n}\n")
                .expect("vdf");
            let vrchat = steam.join(
                "steamapps/compatdata/438100/pfx/drive_c/users/steamuser/AppData/LocalLow/VRChat/VRChat",
            );
            // A cache folder the user chose, holding other things of theirs.
            let chosen = root.join("chosen");
            let cache = chosen.join("Cache-WindowsPlayer");
            let entry = cache.join("0123456789ABCDEF/00000000000000000000000001000000");
            fs::create_dir_all(&entry).expect("entry");
            fs::write(entry.join("__data"), vec![0u8; 4096]).expect("data");
            fs::create_dir_all(&vrchat).expect("vrchat");
            let config = serde_json::json!({ "cache_directory": chosen });
            fs::write(vrchat.join("config.json"), config.to_string()).expect("config");
            let bystanders = [
                chosen.join("holiday.txt"),
                root.join("neighbour.txt"),
                vrchat.join("output_log.txt"),
            ];
            for file in &bystanders {
                fs::write(file, "mine").expect("bystander");
            }
            let location = PathBuf::from(vrchat_paths::vrchat_cache_location());
            assert_eq!(location, cache);

            assert!(asset_bundle_cache::cache_size() >= 4096);
            asset_bundle_cache::sweep_cache_to_size(1);
            asset_bundle_cache::delete_all_cache().expect("delete");

            assert_eq!(asset_bundle_cache::cache_size(), 0);
            assert!(cache.is_dir());
            for file in &bystanders {
                assert_eq!(fs::read_to_string(file).expect("kept"), "mine", "{file:?}");
            }
            assert!(vrchat.join("config.json").is_file());
        },
    );
}
