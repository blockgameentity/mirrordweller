//! Bringing the shared runtime up behind the window.

use std::sync::Arc;

use rune::AppHandle;
use vrcx_0_application_core::{
    RuntimeOperationStatus, recommended_tokio_max_blocking_threads,
    recommended_tokio_worker_threads,
};
use vrcx_0_mcp::McpServerController;
use vrcx_0_platform::app_paths::AppDataDirResolution;
use vrcx_0_runtime_host_desktop::{DesktopRuntimeHostOptions, DesktopRuntimeHostState};

use super::{Backend, Host, actions::WindowActions, events::Sink, tasks::Executor};
use crate::features::desktop::{logging, startup, update::Updater};
use crate::state::State;

/// Why the runtime could not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the data folder could not be opened: {0}")]
    DataDir(String),
    #[error("the background runtime could not start: {0}")]
    Tasks(#[from] std::io::Error),
    #[error("{0}")]
    Host(String),
}

pub struct Started {
    pub backend: Backend,
    /// Must outlive the window: dropping it stops every background task.
    pub runtime: tokio::runtime::Runtime,
    /// Something the user has to be told about the start.
    pub warning: Option<String>,
}

/// Starts the runtime and its services.
pub fn start(app: AppHandle<State>) -> Result<Started, StartError> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let data_dir = vrcx_0_platform::app_paths::resolve_app_data_dir()
        .map_err(|error| StartError::DataDir(error.to_string()))?;
    logging::init(data_dir.current_dir.clone());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(recommended_tokio_worker_threads().min(4))
        .max_blocking_threads(recommended_tokio_max_blocking_threads().min(16))
        .thread_keep_alive(std::time::Duration::from_secs(10))
        .thread_name("vrcx-0-async")
        .enable_all()
        .build()?;
    let entered = runtime.enter();

    let mut warning = None;
    let host = match open(&app, &data_dir, &runtime) {
        Err(error) if startup::is_corruption(&error) => {
            let aside = startup::quarantine(&data_dir.current_dir).map_err(|failed| {
                tracing::error!(error = %failed, "could not move the corrupted database");
                StartError::Host(error.clone())
            })?;
            tracing::error!(
                quarantined = %aside.display(),
                "local database is corrupted; quarantined it to recreate a fresh database"
            );
            warning = Some(startup::quarantine_warning(&aside));
            open(&app, &data_dir, &runtime)
        }
        opened => opened,
    }
    .map_err(|error| {
        tracing::error!(error = %error, "failed to start the runtime host");
        StartError::Host(error)
    })?;

    let mcp = McpServerController::new(host.mcp_runtime());
    let llm = host.llm_endpoints();
    let host = Arc::new(Host { runtime: host, mcp, llm, app: app.clone() });
    host.set_runtime_event_sink(Sink(app.clone()));
    host.set_runtime_host_actions(WindowActions(app));
    drop(entered);

    let backend = Backend::new(host, runtime.handle().clone());
    Ok(Started {
        backend,
        runtime,
        warning,
    })
}

/// Starts everything that writes to the database on its own. Not before the
/// database is checked and upgraded.
pub fn start_services(backend: &Backend) {
    let (Some(host), Some(tasks)) = (backend.host(), backend.runtime_handle()) else {
        return;
    };
    let _entered = tasks.enter();
    host.start_telemetry_runtime();
    host.start_data_services();
    host.start_game_services();
    host.start_desktop_services();
    start_mcp(host, tasks);
}

fn open(
    app: &AppHandle<State>,
    data_dir: &AppDataDirResolution,
    runtime: &tokio::runtime::Runtime,
) -> Result<DesktopRuntimeHostState, String> {
    let quit = app.clone();
    DesktopRuntimeHostState::new(DesktopRuntimeHostOptions {
        realtime_origin: "http://localhost:9000".into(),
        launched_from_autostart: std::env::args().any(|arg| arg == "--autostart"),
        app_data_dir: data_dir.clone(),
        app_version: crate::VERSION.into(),
        app_update_build_label: option_env!("VRCX_0_BUILD_LABEL")
            .unwrap_or_default()
            .to_lowercase(),
        app_update_build_badge: option_env!("VRCX_0_BUILD_BADGE").unwrap_or_default().into(),
        app_update_check_disabled: crate::release::updates_off(),
        updater_port: Arc::new(Updater::new(&data_dir.current_dir, move || {
            quit.update(|s, tx| {
                if crate::features::maintenance::may_exit(s) {
                    tx.quit();
                }
            });
        })),
        database_maintenance_cache_dir: None,
        task_executor: Arc::new(Executor(runtime.handle().clone())),
    })
    .map_err(|error| error.to_string())
}

fn start_mcp(host: &Arc<Host>, tasks: &tokio::runtime::Handle) {
    let host = Arc::clone(host);
    tasks.spawn(async move {
        match host.mcp().start_from_config().await {
            Ok(status) if matches!(status.state, vrcx_0_mcp::McpServerState::Running) => host
                .record_sync(
                    "mcpServer",
                    RuntimeOperationStatus::Running,
                    format!("MCP server listening on port {}.", status.port.unwrap_or_default()),
                    0,
                ),
            Ok(_) => {}
            Err(error) => host.record_sync_failure("mcpServer", error.to_string()),
        }
    });
}
