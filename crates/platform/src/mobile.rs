//! What a phone's app shell hands over at start: a private folder and a way to open links.
//!
//! Desktops find both on their own, so nothing here is set there.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

type LinkOpener = Arc<dyn Fn(&str) + Send + Sync>;
type Notify = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// Whether this build runs on a phone or tablet: one full-screen window, no tray, no VRChat
/// beside it.
pub const IS_MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));

static FILES_DIR: OnceLock<PathBuf> = OnceLock::new();
static LINK_OPENER: RwLock<Option<LinkOpener>> = RwLock::new(None);
static NOTIFY: RwLock<Option<Notify>> = RwLock::new(None);

/// Sets the app-private folder that holds all data. The first call wins.
pub fn set_files_dir(dir: PathBuf) -> bool {
    FILES_DIR.set(dir).is_ok()
}

/// The app-private folder, once the shell has given it.
pub fn files_dir() -> Option<&'static Path> {
    FILES_DIR.get().map(PathBuf::as_path)
}

fn read<T: Clone>(slot: &RwLock<Option<T>>) -> Option<T> {
    slot.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn write<T>(slot: &RwLock<Option<T>>, value: T) {
    *slot.write().unwrap_or_else(PoisonError::into_inner) = Some(value);
}

/// Sets how links leave the app. The window sets it again whenever it is made anew.
pub fn set_link_opener(open: impl Fn(&str) + Send + Sync + 'static) {
    write(&LINK_OPENER, Arc::new(open));
}

/// Hands `url` to the system. False when there is nothing to hand it to.
pub fn open_link(url: &str) -> bool {
    read(&LINK_OPENER).map(|open| open(url)).is_some()
}

/// Sets how a notification's title and body are shown.
pub fn set_notifier(notify: impl Fn(&str, &str) -> bool + Send + Sync + 'static) {
    write(&NOTIFY, Arc::new(notify));
}

/// Shows a notification. False when the system or the user does not allow it.
pub fn notify(title: &str, body: &str) -> bool {
    read(&NOTIFY).is_some_and(|notify| notify(title, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn the_latest_opener_gets_the_link() {
        assert!(!open_link("https://example.com/early"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        for name in ["old", "new"] {
            let seen = seen.clone();
            set_link_opener(move |url| seen.lock().unwrap().push(format!("{name} {url}")));
        }
        assert!(open_link("https://example.com"));
        assert_eq!(*seen.lock().unwrap(), ["new https://example.com"]);
    }

    #[test]
    fn a_refused_notification_is_reported() {
        assert!(!notify("title", "body"));
        set_notifier(|title, body| title == "title" && body == "body");
        assert!(notify("title", "body"));
        assert!(!notify("title", "other"));
    }
}
