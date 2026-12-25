//! The runtime behind the window on Android, where the process outlives the activity.
//!
//! Android may destroy the activity and make a new one in the same process. The old
//! window's runtime then still has the profile open, so it stops before the next starts.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::runtime::Runtime;

use crate::backend::Backend;

/// Android calls an app that keeps the UI thread for five seconds unresponsive.
const STOP_TIMEOUT: Duration = Duration::from_secs(2);

static LIVE: Mutex<Option<(Runtime, Backend)>> = Mutex::new(None);

/// Keeps the runtime until the next window starts.
pub fn hold(runtime: Option<Runtime>, backend: &Backend) {
    *LIVE.lock().unwrap_or_else(PoisonError::into_inner) =
        runtime.map(|runtime| (runtime, backend.clone()));
}

/// Stops what an earlier window left running, and lets go of the profile.
pub fn release() {
    let held = LIVE.lock().unwrap_or_else(PoisonError::into_inner).take();
    let Some((runtime, backend)) = held else {
        return;
    };
    if let Some(host) = backend.host() {
        let _entered = runtime.enter();
        host.stop_for_application_exit("activity-recreated");
        if let Err(error) = host.storage_flush() {
            tracing::warn!(%error, "settings were not saved before the window restarted");
        }
        host.release_profile_lock();
    }
    runtime.shutdown_timeout(STOP_TIMEOUT);
}
