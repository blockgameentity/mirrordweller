//! HTTP through the system's `curl`, which ships with Windows 10, macOS and Linux.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use vrcx_0_core::proxy::with_remote_dns;

/// Releases are only ever fetched over HTTPS, redirects included.
pub const HTTPS: &str = "=https";
const POLL: Duration = Duration::from_millis(200);

pub struct Request<'a> {
    pub url: &'a str,
    pub proxy: Option<&'a str>,
    pub protocols: &'a str,
}

/// Downloads to `dest`, reporting `(bytes so far, total if known)` while it runs.
pub async fn download(
    request: Request<'_>,
    dest: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let headers = sibling(dest, "headers");
    let errors = sibling(dest, "errors");
    let result = run(&request, dest, &headers, &errors, &mut progress).await;
    let message = std::fs::read_to_string(&errors).unwrap_or_default();
    let _ = std::fs::remove_file(&headers);
    let _ = std::fs::remove_file(&errors);
    result.map_err(|error| match message.trim() {
        "" => error,
        message => message.to_string(),
    })
}

async fn run(
    request: &Request<'_>,
    dest: &Path,
    headers: &Path,
    errors: &Path,
    progress: &mut impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let stderr = std::fs::File::create(errors).map_err(|error| error.to_string())?;
    let mut command = command(request);
    command
        .arg("--dump-header")
        .arg(headers)
        .arg("--output")
        .arg(dest)
        .arg("--url")
        .arg(request.url)
        .stderr(stderr);
    let child = command.spawn().map_err(|error| format!("curl: {error}"))?;
    let mut child = KillOnDrop(child);
    loop {
        let status = child.0.try_wait().map_err(|error| error.to_string())?;
        let written = std::fs::metadata(dest).map_or(0, |meta| meta.len());
        let head = std::fs::read_to_string(headers).unwrap_or_default();
        progress(written, content_length(&head));
        match status {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(format!("curl failed ({status})")),
            None => tokio::time::sleep(POLL).await,
        }
    }
}

fn command(request: &Request<'_>) -> Command {
    let mut command = Command::new(program());
    command
        // First, so that a user's curlrc is not read.
        .arg("-q")
        .args(["--fail", "--location", "--silent", "--show-error"])
        .args(["--connect-timeout", "30", "--speed-limit", "1", "--speed-time", "60"])
        .args(["--user-agent", concat!("Mirrordweller/", env!("CARGO_PKG_VERSION"))])
        .args(["--proto", request.protocols, "--proto-redir", request.protocols])
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    if let Some(proxy) = request.proxy.filter(|proxy| !proxy.trim().is_empty()) {
        // In the environment rather than the arguments: it may carry a password.
        command
            .env("ALL_PROXY", with_remote_dns(proxy).as_ref())
            .env("https_proxy", with_remote_dns(proxy).as_ref())
            .env_remove("NO_PROXY")
            .env_remove("no_proxy");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(windows)]
fn program() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root).join("System32").join("curl.exe")
}

#[cfg(not(windows))]
fn program() -> PathBuf {
    PathBuf::from("curl")
}

/// The length announced by the last response, after any redirects.
fn content_length(headers: &str) -> Option<u64> {
    let response = headers.rsplit("HTTP/").next()?;
    if !response.split_whitespace().nth(1)?.starts_with('2') {
        return None;
    }
    response.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse().ok())?
    })
}

fn sibling(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".");
    name.push(extension);
    PathBuf::from(name)
}

struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_length_of_the_final_response() {
        let headers = "HTTP/2 302\r\ncontent-length: 0\r\n\r\nHTTP/2 200\r\nContent-Length: 42\r\n";
        assert_eq!(content_length(headers), Some(42));
        assert_eq!(content_length("HTTP/2 302\r\ncontent-length: 0\r\n"), None);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn downloads_a_local_file_and_refuses_it_over_https_only() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        let dest = dir.path().join("dest");
        std::fs::write(&source, b"payload").unwrap();
        let url = format!("file://{}", source.display());
        let request = |protocols| Request {
            url: &url,
            proxy: None,
            protocols,
        };

        let mut seen = 0;
        download(request("=file"), &dest, |written, _| seen = written)
            .await
            .unwrap();
        assert_eq!((std::fs::read(&dest).unwrap(), seen), (b"payload".to_vec(), 7));
        assert!(download(request(HTTPS), &dest, |_, _| ()).await.is_err());
    }
}
