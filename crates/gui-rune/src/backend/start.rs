//! Bringing the shared runtime up behind the window.

use std::sync::Arc;

use rune::AppHandle;
use tokio::sync::OnceCell;
use vrcx_0_application_core::{
    NoopUpdaterPort, RuntimeOperationStatus, recommended_tokio_max_blocking_threads,
    recommended_tokio_worker_threads,
};
use vrcx_0_mcp::{McpCaller, McpServerController};
use vrcx_0_runtime_host_desktop::{DesktopRuntimeHostOptions, DesktopRuntimeHostState};

use super::{Backend, Host, actions::WindowActions, events::Sink, tasks::Executor};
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

/// Starts the runtime and its services.
///
/// The returned tokio runtime must outlive the window: dropping it stops every
/// background task.
pub fn start(app: AppHandle<State>) -> Result<(Backend, tokio::runtime::Runtime), StartError> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let data_dir = vrcx_0_platform::app_paths::resolve_app_data_dir()
        .map_err(|error| StartError::DataDir(error.to_string()))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(recommended_tokio_worker_threads())
        .max_blocking_threads(recommended_tokio_max_blocking_threads())
        .thread_name("vrcx-0-async")
        .enable_all()
        .build()?;
    let entered = runtime.enter();

    let host = DesktopRuntimeHostState::new(DesktopRuntimeHostOptions {
        realtime_origin: "http://localhost:9000".into(),
        launched_from_autostart: std::env::args().any(|arg| arg == "--autostart"),
        app_data_dir: data_dir,
        app_version: crate::VERSION.into(),
        app_update_build_label: option_env!("VRCX_0_BUILD_LABEL").unwrap_or_default().into(),
        app_update_build_badge: option_env!("VRCX_0_BUILD_BADGE").unwrap_or_default().into(),
        app_update_check_disabled: option_env!("VRCX_0_DISABLE_UPDATE_CHECK") == Some("1"),
        updater_port: Arc::new(NoopUpdaterPort),
        database_maintenance_cache_dir: None,
        task_executor: Arc::new(Executor(runtime.handle().clone())),
    })
    .map_err(|error| StartError::Host(error.to_string()))?;

    let mcp = McpServerController::new(host.mcp_runtime(McpCaller::ExternalServer));
    let host = Arc::new(Host { runtime: host, mcp, assistant: OnceCell::new(), app: app.clone() });
    host.set_runtime_event_sink(Sink(app.clone()));
    host.set_runtime_host_actions(WindowActions(app));
    host.start_telemetry_runtime();
    host.start_data_services();
    host.start_game_services();
    host.start_desktop_services();
    start_mcp(&host, runtime.handle());
    drop(entered);

    let backend = Backend::new(host, runtime.handle().clone());
    Ok((backend, runtime))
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
