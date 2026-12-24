use std::path::PathBuf;

use vrcx_0_persistence::{
    config,
    cookies::{get_default_cookies, save_default_cookies},
    secrets::{init_secrets, CLEANUP_COMPLETED_CONFIG_KEY},
    DatabaseService,
};
use vrcx_0_store_fjall::{CookiesRepo, FjallStore};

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

#[test]
fn headless_plaintext_cookie_write_invalidates_completed_cleanup() {
    let dir = TestDir::new("cookies-headless");
    let db_path = dir.path.join("VRCX-0.sqlite3");
    let db = DatabaseService::new(&db_path).unwrap();
    init_secrets(Some([19; 32]), false);
    config::set_bool(&db, CLEANUP_COMPLETED_CONFIG_KEY, true).unwrap();

    save_default_cookies(&db, "portable-cookie-secret").unwrap();

    assert!(!config::get_bool(&db, CLEANUP_COMPLETED_CONFIG_KEY, false).unwrap());
    assert_eq!(
        get_default_cookies(&db).unwrap().as_deref(),
        Some("portable-cookie-secret")
    );
    drop(db);

    let store = FjallStore::open(db_path.with_extension("fjall")).unwrap();
    let raw = CookiesRepo::new(&store).get_default().unwrap().unwrap();
    assert_eq!(raw, "portable-cookie-secret");
}
