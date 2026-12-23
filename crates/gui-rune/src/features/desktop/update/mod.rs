//! The updater behind `AppUpdateRuntime`: the manifest, download, signature check and
//! install that Tauri's updater plugin provided.

mod blake2b;
mod fetch;
mod install;
mod manifest;
mod minisign;
mod version;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use vrcx_0_application_core::{
    Error, Result, UpdaterCheckRequest, UpdaterDownloadOutcome, UpdaterDownloadProgress,
    UpdaterInstallHandle, UpdaterMetadata, UpdaterPort, UpdaterProgressCallback,
};
use vrcx_0_host_desktop::updater_policy::validate_update_request;

use install::Installed;
use manifest::Release;

/// The key the release was built to trust, as the Tauri build took it.
const PUBLIC_KEY: Option<&str> = option_env!("TAURI_UPDATER_PUBLIC_KEY");
const PREFIX: &str = "vrcx-update-";

pub struct Updater {
    dir: PathBuf,
    /// Ends the application so that an installer can replace it.
    quit: Arc<dyn Fn() + Send + Sync>,
}

/// A verified download; the file goes when the handle does.
struct Pending {
    path: PathBuf,
    target: String,
    signature: String,
}

impl Drop for Pending {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Updater {
    pub fn new(data_dir: &Path, quit: impl Fn() + Send + Sync + 'static) -> Self {
        let dir = data_dir.join("update-cache");
        clean(&dir);
        Self {
            dir,
            quit: Arc::new(quit),
        }
    }

    async fn find(&self, request: &UpdaterCheckRequest) -> Result<Option<Release>> {
        validate_update_request(&request.manifest_url, &request.target)
            .map_err(|error| Error::Custom(error.to_string()))?;
        manifest::allowed(request).map_err(Error::Custom)?;
        std::fs::create_dir_all(&self.dir).map_err(|error| Error::Custom(error.to_string()))?;
        // Numbered: a check and a download may ask at the same time.
        static MANIFESTS: AtomicU64 = AtomicU64::new(0);
        let number = MANIFESTS.fetch_add(1, Ordering::Relaxed);
        let file = self.dir.join(format!("{PREFIX}manifest-{number}.json"));
        let source = fetch::Request {
            url: &request.manifest_url,
            proxy: request.proxy.as_deref(),
            protocols: fetch::HTTPS,
        };
        fetch::download(source, &file, |_, _| ())
            .await
            .map_err(|error| Error::Custom(format!("Failed to check for updates: {error}")))?;
        let json = std::fs::read_to_string(&file).map_err(|error| Error::Custom(error.to_string()));
        let _ = std::fs::remove_file(&file);
        manifest::release(&json?, request).map_err(Error::Custom)
    }

    async fn fetch_artifact(
        &self,
        request: UpdaterCheckRequest,
        on_progress: UpdaterProgressCallback,
    ) -> Result<UpdaterDownloadOutcome> {
        let release = self
            .find(&request)
            .await?
            .ok_or_else(|| Error::Custom("No installable update was found.".into()))?;
        // Without a key nothing could be checked, so nothing is fetched.
        let key = trusted_key()?;
        let pending = Pending {
            path: artifact_path(&self.dir, &release.metadata.version),
            target: request.target.clone(),
            signature: release.asset.signature.clone(),
        };
        let source = fetch::Request {
            url: &release.asset.url,
            proxy: request.proxy.as_deref(),
            protocols: fetch::HTTPS,
        };
        let (mut started, mut seen) = (false, 0);
        fetch::download(source, &pending.path, |written, total| {
            if !started && (total.is_some() || written > 0) {
                started = true;
                on_progress(UpdaterDownloadProgress::Started {
                    content_length: total,
                });
            }
            if written > seen {
                on_progress(UpdaterDownloadProgress::Progress {
                    chunk_length: (written - seen) as usize,
                });
                seen = written;
            }
        })
        .await
        .map_err(|error| Error::Custom(format!("Failed to download update: {error}")))?;
        let pending = tokio::task::spawn_blocking(move || {
            minisign::verify_file(&pending.path, &pending.signature, &key).map(|()| pending)
        })
        .await
        .map_err(|error| Error::Custom(error.to_string()))?
        .map_err(Error::UpdateArtifactInvalid)?;
        on_progress(UpdaterDownloadProgress::Finished);
        Ok(UpdaterDownloadOutcome {
            metadata: release.metadata,
            handle: UpdaterInstallHandle(Box::new(pending)),
        })
    }

    async fn apply(&self, handle: UpdaterInstallHandle) -> Result<()> {
        let pending = handle
            .0
            .downcast::<Pending>()
            .map_err(|_| Error::Custom("Invalid update install handle.".into()))?;
        let key = trusted_key()?;
        let installed = tokio::task::spawn_blocking(move || {
            // Again, right before use: the file has been sitting on disk.
            minisign::verify_file(&pending.path, &pending.signature, &key)
                .map_err(Error::UpdateArtifactInvalid)?;
            install::install(&pending.target, &pending.path).map_err(Error::Custom)
        })
        .await
        .map_err(|error| Error::Custom(format!("Failed to install update: {error}")))??;
        if installed == Installed::Quit {
            (self.quit)();
        }
        Ok(())
    }
}

fn trusted_key() -> Result<minisign::PublicKey> {
    let encoded = PUBLIC_KEY
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| {
            Error::Custom("This build has no updater public key, so it cannot update itself.".into())
        })?;
    minisign::public_key(encoded).map_err(Error::Custom)
}

fn artifact_path(dir: &Path, version: &str) -> PathBuf {
    let safe: String = version
        .chars()
        .take(128)
        .map(|c| match c.is_ascii_alphanumeric() || ".-_".contains(c) {
            true => c,
            false => '_',
        })
        .collect();
    let safe = if safe.is_empty() { "unknown".into() } else { safe };
    dir.join(format!("{PREFIX}{safe}.bin"))
}

/// Removes what an earlier run left, and only what this module writes.
fn clean(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(PREFIX) {
            let path = entry.path();
            let _ = std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir_all(&path));
        }
    }
}

/// The signature `async_trait` gives the port's methods.
type PortFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

impl UpdaterPort for Updater {
    fn check<'life, 'call>(
        &'life self,
        request: UpdaterCheckRequest,
    ) -> PortFuture<'call, Option<UpdaterMetadata>>
    where
        'life: 'call,
        Self: 'call,
    {
        Box::pin(async move { Ok(self.find(&request).await?.map(|release| release.metadata)) })
    }

    fn download<'life, 'call>(
        &'life self,
        request: UpdaterCheckRequest,
        on_progress: UpdaterProgressCallback,
    ) -> PortFuture<'call, UpdaterDownloadOutcome>
    where
        'life: 'call,
        Self: 'call,
    {
        Box::pin(self.fetch_artifact(request, on_progress))
    }

    fn install<'life, 'call>(
        &'life self,
        handle: UpdaterInstallHandle,
    ) -> PortFuture<'call, ()>
    where
        'life: 'call,
        Self: 'call,
    {
        Box::pin(self.apply(handle))
    }
}
