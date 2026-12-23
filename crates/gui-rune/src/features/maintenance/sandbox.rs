//! A real runtime host over a throwaway home folder.
//!
//! Each test runs itself again in a child process whose `HOME` and XDG folders
//! are a temporary directory, so nothing the runtime resolves on its own (the
//! default data folder, its pointer file, VRChat under Steam) can be the user's.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use vrcx_0_application_core::{
    NoopUpdaterPort, RuntimeTask, RuntimeTaskExecutor, RuntimeTaskHandle, TaskJoinFuture,
    TokioTaskHandle,
};
use vrcx_0_contracts::ConfigWriteEntry;
use vrcx_0_runtime_host_desktop::{DesktopRuntimeHostOptions, DesktopRuntimeHostState};

const MARKER: &str = "VRCX_0_MAINTENANCE_SANDBOX";

/// Runs `body` with the sandbox root, in the child that owns it.
pub(super) fn isolated(test: &str, body: fn(&Path, &tokio::runtime::Runtime)) {
    if let Some(root) = std::env::var_os(MARKER) {
        let root = PathBuf::from(root);
        for folder in [dirs_home(), config_home()] {
            assert!(folder.starts_with(&root), "not sandboxed: {}", folder.display());
        }
        let default = vrcx_0_platform::app_paths::default_app_data_dir().expect("data folder");
        assert!(default.starts_with(&root), "not sandboxed: {}", default.display());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio");
        body(&root, &runtime);
        return;
    }
    let sandbox = tempfile::tempdir().expect("temp dir");
    let root = sandbox.path().canonicalize().expect("temp path");
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("home");
    let name = format!("features::maintenance::{test}");
    let output = Command::new(std::env::current_exe().expect("test binary"))
        .args([name.as_str(), "--exact", "--nocapture", "--test-threads=1"])
        .env(MARKER, &root)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .output()
        .expect("child test");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    // A name that matches nothing also succeeds, so look for the one pass.
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}"
    );
}

fn dirs_home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME"))
}

fn config_home() -> PathBuf {
    PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").expect("XDG_CONFIG_HOME"))
}

struct Executor(tokio::runtime::Handle);

impl RuntimeTaskExecutor for Executor {
    fn spawn(&self, task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        Box::new(TokioTaskHandle::new(self.0.spawn(task), join))
    }
}

fn join(_future: TaskJoinFuture<'_>) -> Option<bool> {
    None
}

/// Starts the host as the app does, without starting any service.
pub(super) fn open(
    root: &Path,
    runtime: &tokio::runtime::Runtime,
) -> Result<DesktopRuntimeHostState, String> {
    let _entered = runtime.enter();
    let app_data_dir =
        vrcx_0_platform::app_paths::resolve_app_data_dir().map_err(|error| error.to_string())?;
    assert!(app_data_dir.current_dir.starts_with(root));
    DesktopRuntimeHostState::new(DesktopRuntimeHostOptions {
        realtime_origin: "http://localhost:9".into(),
        launched_from_autostart: false,
        app_data_dir,
        app_version: crate::VERSION.into(),
        app_update_build_label: String::new(),
        app_update_build_badge: String::new(),
        app_update_check_disabled: true,
        updater_port: Arc::new(NoopUpdaterPort),
        database_maintenance_cache_dir: None,
        task_executor: Arc::new(Executor(runtime.handle().clone())),
    })
    .map_err(|error| error.to_string())
}

/// Ends the host as quitting does, so the next one can open the profile.
pub(super) fn close(host: DesktopRuntimeHostState, runtime: &tokio::runtime::Runtime) {
    let _entered = runtime.enter();
    host.stop_for_application_exit("test", || {});
    let _ = host.storage_flush();
    host.release_profile_lock();
}

pub(super) fn put(host: &DesktopRuntimeHostState, key: &str, value: &str) {
    host.config_set_values(vec![ConfigWriteEntry {
        key: key.into(),
        value: value.into(),
    }])
    .expect("write");
}

pub(super) fn get(host: &DesktopRuntimeHostState, key: &str) -> Option<String> {
    host.local_data()
        .config_list_values()
        .expect("read")
        .into_iter()
        .find(|entry| entry.key == key)
        .map(|entry| entry.value)
}
