//! Recovering from a database that can no longer be opened.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use vrcx_0_platform::app_paths::AppPaths;

pub fn is_corruption(error: &str) -> bool {
    let message = error.to_ascii_lowercase();
    message.contains("malformed") || message.contains("not a database")
}

/// Moves the database and its sidecars aside and returns where it went.
pub fn quarantine(data_dir: &Path) -> std::io::Result<PathBuf> {
    let database = AppPaths::from_app_data(data_dir.to_path_buf()).db_file;
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let aside = appended(&database, &format!(".corrupt-{seconds}"));
    std::fs::rename(&database, &aside)?;
    for suffix in ["-wal", "-shm"] {
        let sidecar = appended(&database, suffix);
        if sidecar.exists() {
            let _ = std::fs::rename(&sidecar, appended(&aside, suffix));
        }
    }
    Ok(aside)
}

pub fn quarantine_warning(aside: &Path) -> String {
    format!(
        "The local database was corrupted and could not be opened.\n\nIt was moved to:\n{}\n\n\
         Mirrordweller created a fresh database; please sign in again.",
        aside.display()
    )
}

fn appended(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_the_database_and_its_sidecars() {
        let dir = tempfile::tempdir().unwrap();
        let database = AppPaths::from_app_data(dir.path().to_path_buf()).db_file;
        std::fs::write(&database, b"junk").unwrap();
        std::fs::write(appended(&database, "-wal"), b"wal").unwrap();

        let aside = quarantine(dir.path()).unwrap();

        assert!(!database.exists() && !appended(&database, "-wal").exists());
        assert_eq!(std::fs::read(&aside).unwrap(), b"junk");
        assert_eq!(std::fs::read(appended(&aside, "-wal")).unwrap(), b"wal");
        assert!(is_corruption("database disk image is MALFORMED"));
        assert!(!is_corruption("permission denied"));
    }
}
