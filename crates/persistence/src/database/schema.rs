use crate::database::DatabaseService;
use crate::Error;

/// VRCX-0's own schema generation, stored under `VRCX_0_databaseVersion`.
/// It is a separate number line from upstream VRCX's `databaseVersion`; the two
/// are never compared or copied into each other.
pub const VRCX0_SCHEMA_VERSION: i64 = 18;

pub const VRCX0_SCHEMA_VERSION_KEY: &str = "VRCX_0_databaseVersion";
/// Upstream VRCX's schema generation, as written by upstream into an imported
/// database. VRCX-0 only advances it after applying upstream's own catch-up
/// fixes, so it always names the upstream layout the database matches.
const UPSTREAM_SCHEMA_VERSION_KEY: &str = "databaseVersion";

fn parse_version(value: &str) -> i64 {
    value.trim().parse::<i64>().unwrap_or(0)
}

pub fn read_vrcx0_schema_version(db: &DatabaseService) -> Result<i64, Error> {
    Ok(parse_version(&crate::config::get_string(
        db,
        VRCX0_SCHEMA_VERSION_KEY,
        "0",
    )?))
}

pub fn write_vrcx0_schema_version(db: &DatabaseService, version: i64) -> Result<(), Error> {
    crate::config::set_string(db, VRCX0_SCHEMA_VERSION_KEY, &version.to_string())
}

pub fn read_upstream_schema_version(db: &DatabaseService) -> Result<i64, Error> {
    Ok(parse_version(&crate::config::get_string(
        db,
        UPSTREAM_SCHEMA_VERSION_KEY,
        "0",
    )?))
}

pub fn write_upstream_schema_version(db: &DatabaseService, version: i64) -> Result<(), Error> {
    crate::config::set_string(db, UPSTREAM_SCHEMA_VERSION_KEY, &version.to_string())
}

#[cfg(test)]
mod schema_version_tests {
    use super::*;
    use crate::database::DatabaseService;

    fn test_db(name: &str) -> DatabaseService {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("vrcx-0-{name}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        DatabaseService::new(&dir.join("VRCX-0.sqlite3")).unwrap()
    }

    #[test]
    fn schema_version_lines_are_independent() {
        let db = test_db("schema-version-lines");
        assert_eq!(read_vrcx0_schema_version(&db).unwrap(), 0);
        assert_eq!(read_upstream_schema_version(&db).unwrap(), 0);

        write_upstream_schema_version(&db, 17).unwrap();
        assert_eq!(read_vrcx0_schema_version(&db).unwrap(), 0);

        write_vrcx0_schema_version(&db, VRCX0_SCHEMA_VERSION).unwrap();
        assert_eq!(read_upstream_schema_version(&db).unwrap(), 17);
        assert_eq!(
            read_vrcx0_schema_version(&db).unwrap(),
            VRCX0_SCHEMA_VERSION
        );
    }
}
