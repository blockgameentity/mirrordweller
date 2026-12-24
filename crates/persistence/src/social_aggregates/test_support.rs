use std::path::PathBuf;
use std::sync::Arc;

use crate::database::DatabaseService;
pub(super) use crate::realtime::ensure_realtime_tables;

use super::*;

pub(super) struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vrcx-0-social-aggregates-{name}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(super) fn test_db(name: &str) -> (TestDir, Arc<DatabaseService>) {
    let dir = TestDir::new(name);
    let db = Arc::new(DatabaseService::new(&dir.path.join("VRCX-0.sqlite3")).unwrap());
    (dir, db)
}

pub(super) fn create_game_log_tables(_db: &DatabaseService) {}

pub(super) fn favorite_friend_input(action: FavoriteAction, dry_run: bool) -> FavoriteLocalInput {
    FavoriteLocalInput {
        kind: vrcx_0_core::FavoriteEntityKind::Friend,
        entity_id: "usr_alice".into(),
        group: "AI Picks".into(),
        action,
        dry_run,
    }
}

pub(super) fn insert_join_leave(
    db: &DatabaseService,
    created_at: &str,
    kind: &str,
    display_name: &str,
    user_id: &str,
    location: &str,
    millis: i64,
) {
    use vrcx_0_store_fjall::keys::parse_iso_to_ms;
    use vrcx_0_store_fjall::{GameLogKind, GameLogRecord, GameLogRepo};

    db.with_store(|store| {
        GameLogRepo::new(store).append(
            "",
            GameLogRecord {
                kind: Some(GameLogKind::JoinLeave),
                created_at: created_at.into(),
                created_at_ms: parse_iso_to_ms(created_at),
                event_type: kind.into(),
                display_name: display_name.into(),
                location: location.into(),
                user_id: user_id.into(),
                time_ms: millis,
                ..GameLogRecord::default()
            },
        )?;
        Ok(())
    })
    .unwrap();
}
