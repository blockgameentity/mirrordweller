//! Logging to the same places the Tauri build logged to: its own events to stderr,
//! errors and panics to the error log in the data folder.

use std::fmt::{Debug, Write as _};
use std::io::Write as _;
use std::path::PathBuf;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};
use vrcx_0_platform::error_log::{ErrorLogWriter, append_panic_error_log_with_version};

/// Installs the subscriber and panic hook. Call once, before the runtime starts.
pub fn init(data_dir: PathBuf) {
    let default_hook = std::panic::take_hook();
    let panics = data_dir.clone();
    std::panic::set_hook(Box::new(move |info| {
        append_panic_error_log_with_version(&panics, info, crate::VERSION);
        default_hook(info);
    }));
    let _ = tracing::subscriber::set_global_default(Log {
        data_dir: Some(data_dir),
    });
}

/// For the VR overlay process: the app reports how it ended, so it keeps no log of its own.
pub fn init_stderr() {
    let _ = tracing::subscriber::set_global_default(Log { data_dir: None });
}

struct Log {
    data_dir: Option<PathBuf>,
}

fn ours(target: &str) -> bool {
    // The program is named after the app; its library crates keep the VRCX-0 prefix.
    target == "mirrordweller"
        || target.starts_with("mirrordweller::")
        || target == "vrcx_0"
        || target.starts_with("vrcx_0::")
        || target.starts_with("vrcx_0_")
}

impl Subscriber for Log {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.is_event() && *metadata.level() <= Level::INFO && ours(metadata.target())
    }

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        let mut line = Line(format!("{} {}:", metadata.level(), metadata.target()));
        event.record(&mut line);
        let _ = writeln!(
            std::io::stderr(),
            "{} {}",
            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.6fZ"),
            line.0
        );
        if let (&Level::ERROR, Some(data_dir)) = (metadata.level(), &self.data_dir) {
            // The writer appends its entry when it is dropped.
            let mut writer = ErrorLogWriter::new_with_version(data_dir.clone(), crate::VERSION);
            let _ = writer.write_all(line.0.as_bytes());
        }
    }

    // Spans are not recorded: nothing here asks for them.
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let _ = match field.name() {
            "message" => write!(self.0, " {value:?}"),
            name => write!(self.0, " {name}={value:?}"),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_from_our_crates_reach_the_error_log() {
        let dir = tempfile::tempdir().unwrap();
        let log = Log {
            data_dir: Some(dir.path().to_path_buf()),
        };
        tracing::subscriber::with_default(log, || {
            tracing::error!(target: "vrcx_0_test", code = 7, "it broke");
            tracing::error!(target: "someone_else", "not ours");
            tracing::info!(target: "vrcx_0_test", "only on stderr");
        });
        let written: String = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
            .collect();
        assert!(written.contains("it broke code=7"), "{written}");
        assert!(!written.contains("not ours") && !written.contains("only on stderr"));
    }
}
