//! Handlers run on the UI thread and async tasks on the runtime's workers.
//! Blocking work goes inside `Backend::blocking`, `spawn_blocking` or a thread.

use std::collections::BTreeSet;

use crate::gui_sources::{closing, enclosing_function, occurrences, production_sources, Source};

/// File, process and waiting primitives.
const BLOCKING: &[&str] = &[
    "std::fs::",
    "use std::{fs",
    "File::open(",
    "File::create(",
    "OpenOptions::new(",
    "Command::new(",
    "thread::sleep(",
    "block_on(",
    "blocking_lock(",
    "blocking_recv(",
    "shell_actions::",
];

/// Slow host operations. Each must still exist, or the rule watches nothing.
const EXPENSIVE: &[&str] = &[
    "file_base64(",
    "write_config_file_with_cache_cleanup(",
    ".world_friend_visits(",
    ".set_autostart_preference(",
    "spawn_replacement(",
    "stop_for_application_exit(",
    "verify_file(",
];

mod exceptions;
use exceptions::EXCEPTIONS;

/// Byte ranges whose code runs off the UI thread and the async workers.
fn offloaded(code: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for needle in ["spawn_blocking(", "thread::spawn("] {
        for index in occurrences(code, needle) {
            let open = index + needle.len() - 1;
            spans.push((open, closing(code, open)));
        }
    }
    // Only the work closure of `blocking(name, work, land)`: `land` is UI code.
    for index in occurrences(code, ".blocking(") {
        let open = index + ".blocking".len();
        let end = closing(code, open);
        let (mut at, mut commas, mut start) = (open + 1, 0, end);
        while at < end {
            match code.as_bytes()[at] {
                b'(' | b'[' | b'{' => at = closing(code, at),
                b',' => {
                    commas += 1;
                    if commas == 1 {
                        start = at;
                    } else {
                        break;
                    }
                    at += 1;
                }
                _ => at += 1,
            }
        }
        spans.push((start, at.min(end)));
    }
    spans
}

/// The calls that block outside an offloader, as (function, line).
fn blocking_lines(source: &Source) -> Vec<(&str, &str)> {
    let spans = offloaded(&source.code);
    let mut found = Vec::new();
    for &needle in BLOCKING.iter().chain(EXPENSIVE) {
        for index in occurrences(&source.code, needle) {
            let line = source.line(index);
            let declaration = source.code[..index].ends_with("fn ")
                || line.starts_with("use vrcx_0_")
                // The needles catch what the import is used for.
                || line == "use std::fs::File;"
                // A type path, not a file system call.
                || source.code[index..].starts_with("std::fs::Permissions::");
            let inside = spans
                .iter()
                .any(|&(start, end)| start < index && index < end);
            if !declaration && !inside {
                let function = enclosing_function(&source.code, index).map_or("", |(name, _)| name);
                found.push((function, line));
            }
        }
    }
    found
}

#[test]
fn gui_blocking_work_leaves_the_ui_thread_and_async_workers() {
    let mut used = BTreeSet::new();
    let mut violations = Vec::new();
    let sources = production_sources();
    for source in &sources {
        for (function, line) in blocking_lines(source) {
            match EXCEPTIONS
                .iter()
                .position(|(file, name, _)| *file == source.file && *name == function)
            {
                Some(index) => {
                    used.insert(index);
                }
                None => violations.push(format!("{}: fn {function}: {line}", source.file)),
            }
        }
    }
    for (index, (file, function, _)) in EXCEPTIONS.iter().enumerate() {
        if !used.contains(&index) {
            violations.push(format!("stale exception {file}: fn {function}"));
        }
    }
    for needle in EXPENSIVE {
        if sources
            .iter()
            .all(|s| occurrences(&s.code, needle).is_empty())
        {
            violations.push(format!("{needle} is gone from gui-rune: update EXPENSIVE"));
        }
    }
    violations.sort();
    violations.dedup();
    assert!(
        violations.is_empty(),
        "blocking work must run in Backend::blocking or spawn_blocking, or be registered in EXCEPTIONS with a reason:\n{}",
        violations.join("\n")
    );
}

#[test]
fn blocking_outside_an_offloader_is_reported() {
    let source = Source::new(
        "x.rs",
        "fn a(s: &S) {\n    std::fs::read(p);\n    s.backend.blocking(\"n\", move |_| std::fs::write(p, c), |s, r, _| {\n        std::fs::remove_file(p);\n    });\n    s.backend.call(\"n\", |host| async move {\n        file_base64(&p);\n        spawn_blocking(move || Command::new(\"x\"));\n    }, land);\n    decode_file_base64(x);\n}",
    );
    assert_eq!(
        blocking_lines(&source),
        [
            ("a", "std::fs::read(p);"),
            ("a", "std::fs::remove_file(p);"),
            ("a", "file_base64(&p);"),
        ]
    );
}
