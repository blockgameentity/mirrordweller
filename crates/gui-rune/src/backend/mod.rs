//! The bridge between the interface and the shared desktop runtime.
//!
//! Handlers run on the UI thread and never wait. They ask [`Backend`] for work;
//! it runs on the async runtime and lands its answer back in [`State`] through
//! Rune's [`AppHandle`], which wakes the window.
//!
//! A test, a snapshot and `VRCX_0_OFFLINE=1` get an offline backend: it runs
//! nothing and records the name of every call, so a test can assert on them.

pub mod actions;
pub mod events;
mod start;
mod tasks;

use std::fmt;
use std::future::Future;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use rune::{AppHandle, Tx};
use vrcx_0_llm::LlmEndpoints;
use vrcx_0_mcp::McpServerController;
use vrcx_0_runtime_host_desktop::DesktopRuntimeHostState;

use crate::state::State;

pub use start::{StartError, Started, start, start_services};

/// The running host: `host.social()`, `host.local_data()` and the rest of
/// [`DesktopRuntimeHostState`] are reachable through [`Deref`].
pub struct Host {
    runtime: DesktopRuntimeHostState,
    mcp: McpServerController,
    llm: LlmEndpoints,
    app: AppHandle<State>,
}

impl Deref for Host {
    type Target = DesktopRuntimeHostState;

    fn deref(&self) -> &Self::Target {
        &self.runtime
    }
}

impl Host {
    /// The local MCP server.
    #[must_use]
    pub fn mcp(&self) -> &McpServerController {
        &self.mcp
    }

    /// The language models set up for translating.
    #[must_use]
    pub fn llm(&self) -> &LlmEndpoints {
        &self.llm
    }

    /// The window and the state, from any thread.
    #[must_use]
    pub fn app(&self) -> &AppHandle<State> {
        &self.app
    }
}

struct Online {
    host: Arc<Host>,
    tasks: tokio::runtime::Handle,
}

/// Cheap to clone; every feature reaches the host through `state.backend`.
#[derive(Clone, Default)]
pub struct Backend {
    online: Option<Arc<Online>>,
    offline_calls: Arc<Mutex<Vec<&'static str>>>,
}

impl fmt::Debug for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Backend").field("online", &self.is_online()).finish()
    }
}

impl Backend {
    pub(crate) fn new(host: Arc<Host>, tasks: tokio::runtime::Handle) -> Self {
        Self {
            online: Some(Arc::new(Online { host, tasks })),
            offline_calls: Arc::default(),
        }
    }

    /// Whether a real host is behind this handle.
    #[must_use]
    pub fn is_online(&self) -> bool {
        self.online.is_some()
    }

    /// The host, for a cheap synchronous read such as a snapshot already in
    /// memory. Anything that touches disk or the network goes through
    /// [`Backend::blocking`] or [`Backend::call`].
    #[must_use]
    pub fn host(&self) -> Option<&Arc<Host>> {
        self.online.as_ref().map(|online| &online.host)
    }

    /// The async runtime behind an online backend.
    #[must_use]
    pub fn runtime_handle(&self) -> Option<&tokio::runtime::Handle> {
        self.online.as_ref().map(|online| &online.tasks)
    }

    /// The calls an offline backend was asked for, oldest first.
    #[must_use]
    pub fn calls(&self) -> Vec<&'static str> {
        self.offline_calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    /// Runs async host work and lands its result on the UI thread.
    ///
    /// `land` receives the current state, which may have moved on since the
    /// request: compare an id or a generation before overwriting a newer answer.
    pub fn call<T, E, Fut>(
        &self,
        name: &'static str,
        work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
        land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
    ) where
        T: Send + 'static,
        E: fmt::Display,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.call_if(name, work, |s, result, tx| {
            land(s, result, tx);
            true
        });
    }

    /// [`Backend::call`] for what repeats by itself: `land` says whether it changed
    /// anything on screen, and the window is only drawn again when it did.
    pub fn call_if<T, E, Fut>(
        &self,
        name: &'static str,
        work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
        land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) -> bool + Send + 'static,
    ) where
        T: Send + 'static,
        E: fmt::Display,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
    {
        let Some(online) = &self.online else {
            self.record(name);
            return;
        };
        let host = Arc::clone(&online.host);
        online.tasks.spawn(async move {
            let app = host.app().clone();
            let result = work(host).await.map_err(|error| error.to_string());
            if let Err(error) = &result {
                tracing::warn!(call = name, %error, "backend call failed");
            }
            app.update_if(move |s, tx| {
                let failed = result.is_err();
                if let Err(error) = &result {
                    crate::features::maintenance::sqlite_failure(s, error);
                }
                land(s, result, tx) || failed
            });
        });
    }

    /// Runs synchronous host work, such as a database read, off the UI thread.
    pub fn blocking<T, E>(
        &self,
        name: &'static str,
        work: impl FnOnce(&Host) -> Result<T, E> + Send + 'static,
        land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
    ) where
        T: Send + 'static,
        E: fmt::Display + Send + 'static,
    {
        self.blocking_if(name, work, |s, result, tx| {
            land(s, result, tx);
            true
        });
    }

    /// [`Backend::blocking`] that draws the window again only when `land` says so.
    pub fn blocking_if<T, E>(
        &self,
        name: &'static str,
        work: impl FnOnce(&Host) -> Result<T, E> + Send + 'static,
        land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) -> bool + Send + 'static,
    ) where
        T: Send + 'static,
        E: fmt::Display + Send + 'static,
    {
        self.call_if(
            name,
            move |host| async move {
                tokio::task::spawn_blocking(move || work(&host).map_err(|error| error.to_string()))
                    .await
                    .map_err(|error| error.to_string())?
            },
            land,
        );
    }

    /// Fire-and-forget: a failure becomes a toast and success needs no change.
    pub fn send<T, E, Fut>(
        &self,
        name: &'static str,
        work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    ) where
        T: Send + 'static,
        E: fmt::Display,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.call_if(name, work, |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
                true
            } else {
                false
            }
        });
    }

    fn record(&self, name: &'static str) {
        if let Ok(mut calls) = self.offline_calls.lock() {
            calls.push(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offline_backend_records_calls_and_runs_nothing() {
        let backend = Backend::default();
        backend.call(
            "probe",
            |_host| async { Err::<(), _>("never runs") },
            |_s, _result, _tx| panic!("an offline call must not land"),
        );
        backend.clone().blocking("read", |_host| Ok::<_, String>(1), |_s, _r, _tx| {});
        assert_eq!(backend.calls(), ["probe", "read"]);
        assert!(!backend.is_online());
        assert!(backend.host().is_none());
    }
}
