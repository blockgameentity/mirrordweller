//! Following the log as the game writes it, and searching once typing rests.

use std::sync::Arc;
use std::time::Duration;

use vrcx_0_host_desktop::vrchat_log::{
    self as host_log, VrchatLogEntriesReadOutput, VrchatLogTailReadInput,
};

use super::load::{Tail, choose, entry, files_of, list, query, read};
use super::{log, File};
use crate::i18n;
use crate::state::State;
use crate::vrchatlog::{self, Entry, TAIL_LIMIT};

/// How long typing rests before the file is searched.
const DEBOUNCE: Duration = Duration::from_millis(250);

/// Runs the follow timer while the page is up and follow is on.
pub(super) fn restart_timer(s: &mut State) {
    let log = log(s);
    log.timer += 1;
    log.tail_busy = false;
    if log.visible && log.prefs.follow_latest {
        let timer = log.timer;
        wait(s, timer);
    }
}

fn wait(s: &State, timer: u64) {
    s.backend.call(
        "vrchat_log_follow_tick",
        |_| async {
            tokio::time::sleep(Duration::from_millis(vrchatlog::FOLLOW_INTERVAL_MS)).await;
            Ok::<_, String>(())
        },
        move |s, _, _tx| {
            if log(s).timer == timer {
                tick(s);
                wait(s, timer);
            }
        },
    );
}

fn tick(s: &mut State) {
    let log = log(s);
    if log.tail_busy || log.loading || log.unavailable.is_some() {
        return;
    }
    log.tail_busy = true;
    let timer = log.timer;
    s.backend.blocking(
        "app__vrchat_log_files_list",
        |_| host_log::files_list().map(files_of).map_err(|e| e.to_string()),
        move |s, result, _tx| {
            let log = self::log(s);
            if log.timer != timer {
                return;
            }
            log.tail_busy = false;
            match result {
                Ok(files) => followed(s, files),
                Err(error) => tail_failed(s, error),
            }
        },
    );
}

/// A poll that failed says so on the page, not with a message every two
/// seconds, and looks at the files again.
fn tail_failed(s: &mut State, error: String) {
    let preferred = log(s).selected_file.clone();
    log(s).error = Some(format!("{} {error}", i18n::display("view.tools.vrchat_log.error_tail")));
    list(s, preferred, false);
}

/// Moves to a newer file when the game starts one, else reads what was added.
pub(super) fn followed(s: &mut State, files: Vec<File>) {
    let log = log(s);
    let latest = choose(&files, "");
    log.files = files;
    if latest != log.selected_file {
        log.clear_entries();
        log.selected_file = latest;
        read(s);
        return;
    }
    let Some(tail) = log.tail.clone() else { return };
    let Some(file) = log.files.iter().find(|file| file.name == log.selected_file) else { return };
    if (file.size == tail.size && file.modified == tail.modified) || log.prefs.levels.is_empty() {
        return;
    }
    let prefs = log.prefs.clone();
    let input = VrchatLogTailReadInput {
        file_name: Some(log.selected_file.clone()),
        after_line_number: Some(tail.last_line),
        file_size: Some(tail.size),
        limit: u32::try_from(TAIL_LIMIT).ok(),
        query: query(&prefs),
        query_case_sensitive: Some(prefs.search_case_sensitive),
        query_regex: Some(prefs.search_regex),
        levels: Some(prefs.levels),
        categories: (!prefs.categories.is_empty()).then_some(prefs.categories),
    };
    log.tail_busy = true;
    let generation = log.generation;
    s.backend.blocking(
        "app__vrchat_log_tail_read",
        move |_| host_log::tail_read(input).map_err(|e| e.to_string()),
        move |s, result, _tx| {
            let log = self::log(s);
            log.tail_busy = false;
            if log.generation != generation {
                return;
            }
            match result {
                Ok(out) => appended(s, out),
                Err(error) => tail_failed(s, error),
            }
        },
    );
}

pub(super) fn appended(s: &mut State, out: VrchatLogEntriesReadOutput) {
    let log = log(s);
    if out.file_name != log.selected_file {
        return;
    }
    let shorter = log.tail.as_ref().is_some_and(|tail| out.total_lines < tail.last_line);
    if out.reset_required || shorter {
        log.clear_entries();
        read(s);
        return;
    }
    log.tail = Some(Tail {
        last_line: out.last_line_number,
        size: out.file_size,
        modified: out.file_modified_at,
    });
    if out.entries.is_empty() {
        return;
    }
    let incoming: Vec<Entry> = out.entries.into_iter().map(entry).collect();
    let known: std::collections::BTreeSet<i64> =
        log.entries.iter().map(|e| e.line_number).collect();
    log.total += incoming.iter().filter(|e| !known.contains(&e.line_number)).count();
    log.categories = vrchatlog::merge_categories(&log.categories, &incoming);
    log.entries = Arc::new(vrchatlog::merge_entries(&log.entries, &incoming, true));
    // Lines trimmed from the front cannot stay selected.
    let first = log.entries.first().map_or(0, |e| e.line_number);
    log.selected.retain(|line| *line >= first);
}

/// Searches once typing has rested.
pub fn searched(s: &mut State) {
    let log = log(s);
    if log.search.text == log.prefs.search_query {
        return;
    }
    log.typing += 1;
    let typing = log.typing;
    log.prefs.search_query = log.search.text.clone();
    s.backend.call(
        "vrchat_log_search_wait",
        |_| async {
            tokio::time::sleep(DEBOUNCE).await;
            Ok::<_, String>(())
        },
        move |s, _, _tx| {
            if self::log(s).typing == typing {
                super::filtered(s);
            }
        },
    );
}
