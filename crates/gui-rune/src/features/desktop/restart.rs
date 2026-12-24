//! Starting the replacement process for a restart, and handing over to it.
//!
//! The replacement gets a pipe on its standard input that the old process holds open.
//! The system closes it when the old process is gone, so the replacement knows the
//! one-instance lock, the database and the tray are free, without polling for a
//! process id.

use std::ffi::OsString;
use std::io::Read;
use std::path::PathBuf;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

/// Set on a replacement: wait for standard input to close before starting.
const HANDOVER: &str = "VRCX_0_AWAIT_EXIT";
/// Longer than a clean quit takes, which gives up flushing after five seconds.
const LIMIT: Duration = Duration::from_secs(30);

/// The old process's end of the pipe. Never written, only held until exit.
static HELD: Mutex<Option<ChildStdin>> = Mutex::new(None);

/// Gives up the one-instance lock and starts this application again. The caller has
/// already stopped the runtime and released the profile, and quits next.
pub fn spawn_replacement() -> std::io::Result<()> {
    // In a test the running program is the test runner: starting it again would run
    // the same tests, which restart again, without end.
    if cfg!(test) {
        return Ok(());
    }
    if vrcx_0_platform::mobile::IS_MOBILE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "an app on a phone cannot restart itself",
        ));
    }
    let program = program(
        std::env::current_exe()?,
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
    );
    // So that the name is free even where it outlives the pipe.
    rune::release_instance();
    let mut child = Command::new(program)
        // A restart is asked for by someone at the window: it must not start minimised.
        .args(std::env::args_os().skip(1).filter(|arg| arg != "--autostart"))
        .env(HANDOVER, "1")
        .stdin(Stdio::piped())
        .spawn()?;
    if let Ok(mut held) = HELD.lock() {
        *held = child.stdin.take();
    }
    Ok(())
}

/// In a replacement, waits for the process it replaces to end. Call before claiming
/// the one-instance lock.
pub fn await_predecessor() {
    if std::env::var_os(HANDOVER).is_none() {
        return;
    }
    // Not for anything this process starts.
    std::env::remove_var(HANDOVER);
    if !closed_within(std::io::stdin(), LIMIT) {
        eprintln!("Mirrordweller: the previous process did not end in time; starting anyway.");
    }
}

/// Whether `source` reaches its end within `limit`.
fn closed_within(mut source: impl Read + Send + 'static, limit: Duration) -> bool {
    let (ended, end) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut source, &mut std::io::sink());
        let _ = ended.send(());
    });
    end.recv_timeout(limit).is_ok()
}

/// What to run: the AppImage rather than the binary inside its mount, and the new file
/// where a package update replaced the running one.
fn program(exe: PathBuf, appimage: Option<OsString>, appdir: Option<OsString>) -> PathBuf {
    match (appimage, appdir) {
        (Some(image), Some(dir)) if exe.starts_with(&dir) => return image.into(),
        _ => {}
    }
    match exe.to_str().and_then(|path| path.strip_suffix(" (deleted)")) {
        Some(path) => path.into(),
        None => exe,
    }
}

#[cfg(test)]
mod tests;
