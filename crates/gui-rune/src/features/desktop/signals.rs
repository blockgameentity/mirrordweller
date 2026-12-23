//! SIGTERM and SIGINT (Ctrl-C) end the app the way Quit does, flushing first.

#[cfg(unix)]
struct Signals {
    interrupt: tokio::signal::unix::Signal,
    terminate: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Signals {
    /// Takes over from the default handlers at once. Needs a tokio context.
    fn new() -> std::io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    async fn next(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
    }
}

#[cfg(windows)]
struct Signals(tokio::signal::windows::CtrlC);

#[cfg(windows)]
impl Signals {
    fn new() -> std::io::Result<Self> {
        tokio::signal::windows::ctrl_c().map(Self)
    }

    async fn next(&mut self) {
        self.0.recv().await;
    }
}

/// Calls `quit` on the first signal. A second one ends the process as it stands, so a
/// stuck shutdown can still be stopped from the terminal.
pub fn watch(tasks: &tokio::runtime::Handle, quit: impl FnOnce() + Send + 'static) {
    let _entered = tasks.enter();
    match Signals::new() {
        Ok(mut signals) => {
            tasks.spawn(async move {
                signals.next().await;
                quit();
                signals.next().await;
                std::process::exit(130);
            });
        }
        Err(error) => tracing::warn!(%error, "termination signals are not handled"),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_termination_signal_arrives() {
        let mut signals = Signals::new().unwrap();
        for name in ["-TERM", "-INT"] {
            let sent = std::process::Command::new("kill")
                .args([name, &std::process::id().to_string()])
                .status()
                .unwrap();
            assert!(sent.success());
            tokio::time::timeout(std::time::Duration::from_secs(10), signals.next())
                .await
                .unwrap_or_else(|_| panic!("{name} did not arrive"));
        }
    }
}
