use std::sync::Arc;

use vrcx_0_host_desktop::vrchat_log::{VrchatLogEntriesReadOutput, VrchatLogEntryOutput};

use super::follow::{appended, followed};
use super::load::{choose, Tail};
use super::*;

fn file(name: &str, latest: bool) -> File {
    File { name: name.into(), modified: None, size: 10, latest }
}

fn out(lines: &[u32], total_lines: u32) -> VrchatLogEntriesReadOutput {
    let entries = lines
        .iter()
        .map(|&line| VrchatLogEntryOutput {
            timestamp: String::new(),
            level: "Debug".into(),
            category: Some("Behaviour".into()),
            message: format!("line {line}"),
            raw: format!("line {line}"),
            line_number: line,
            end_line_number: line,
            file_name: "a".into(),
            continuation_lines: Vec::new(),
        })
        .collect();
    VrchatLogEntriesReadOutput {
        file_name: "a".into(),
        entries,
        level_counts: None,
        offset: 0,
        next_offset: None,
        total_entries: 0,
        total_lines,
        last_line_number: total_lines,
        file_size: 20,
        file_modified_at: None,
        reset_required: false,
    }
}

fn state() -> State {
    let mut s = State::default();
    let log = &mut s.features.tools.log;
    log.selected_file = "a".into();
    log.files = vec![file("a", true)];
    log.tail = Some(Tail { last_line: 2, size: 10, modified: None });
    s
}

#[test]
fn the_latest_file_is_chosen_when_the_remembered_one_is_gone() {
    let files = [file("old", false), file("new", true)];
    assert_eq!(choose(&files, "old"), "old");
    assert_eq!(choose(&files, "gone"), "new");
    assert_eq!(choose(&[], "gone"), "");
}

#[test]
fn followed_lines_are_appended_once() {
    let mut s = state();
    appended(&mut s, out(&[1, 2], 2));
    appended(&mut s, out(&[2, 3], 3));
    let log = &s.features.tools.log;
    assert_eq!(log.entries.len(), 3);
    assert_eq!(log.total, 3);
    assert_eq!(log.categories, ["Behaviour"]);
}

#[test]
fn a_file_that_shrank_is_read_again() {
    let mut s = state();
    appended(&mut s, out(&[1, 2], 2));
    appended(&mut s, out(&[], 1));
    assert!(s.features.tools.log.entries.is_empty());
    assert!(s.backend.calls().contains(&"app__vrchat_log_entries_read"));
}

#[test]
fn a_newer_log_takes_over_while_following() {
    let mut s = state();
    followed(&mut s, vec![file("a", false), file("b", true)]);
    assert_eq!(s.features.tools.log.selected_file, "b");
    assert!(s.backend.calls().contains(&"app__vrchat_log_entries_read"));
}

#[test]
fn selected_entries_copy_oldest_first() {
    let mut s = state();
    appended(&mut s, out(&[1, 2, 3], 3));
    toggle_line(&mut s, 3);
    toggle_line(&mut s, 1);
    assert_eq!(s.features.tools.log.selected_text(), "line 1\n\nline 3");
    toggle_all(&mut s);
    assert!(s.features.tools.log.all_selected());
    toggle_all(&mut s);
    assert!(s.features.tools.log.selected.is_empty());
}

#[test]
fn a_regex_that_does_not_compile_is_said_rather_than_searched() {
    let mut s = state();
    s.features.tools.log.entries = Arc::default();
    s.features.tools.log.prefs.search_query = "(".into();
    toggle_regex(&mut s);
    assert!(s.features.tools.log.bad_pattern());
    assert!(!s.backend.calls().contains(&"app__vrchat_log_entries_read"));
}

#[test]
fn matches_are_byte_ranges_of_the_message() {
    let matcher = Matcher::build("ß", false, false).unwrap();
    assert_eq!(rows::matches(&matcher, "aßb"), std::iter::once(1..3).collect::<Vec<_>>());
}
