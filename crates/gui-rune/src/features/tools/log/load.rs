//! Reading the log: the file list, the newest page, older pages and, while
//! following, what was appended.

use std::sync::Arc;

use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;
use vrcx_0_host_desktop::vrchat_log::{
    self as host_log, VrchatLogEntriesReadInput, VrchatLogEntriesReadOutput, 
};

use super::follow::restart_timer;
use super::{File, LIST_KEY, PREFS_KEY, log};
use crate::i18n;
use crate::state::State;
use crate::vrchatlog::{self, Entry, PAGE_LIMIT, Prefs};


#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Tail {
    pub last_line: u32,
    pub size: u64,
    pub modified: Option<String>,
}

/// The page opened or closed.
pub fn visible(s: &mut State, on: bool) {
    let was = std::mem::replace(&mut log(s).visible, on);
    if was == on {
        return;
    }
    log(s).timer += 1;
    if !on {
        return;
    }
    s.backend.blocking(
        "app__vrchat_log_prefs",
        |host| {
            let capability = current_host_capabilities().vrchat_path_discovery;
            let unavailable = (!capability.available)
                .then(|| capability.reason.unwrap_or_default());
            let stored = host.storage_get(PREFS_KEY);
            Ok::<_, String>((unavailable, stored))
        },
        |s, result, _tx| {
            let Ok((unavailable, stored)) = result else { return };
            let stored = stored.and_then(|raw| serde_json::from_str(&raw).ok());
            let log = log(s);
            log.unavailable = unavailable;
            log.prefs = Prefs::normalize(stored.as_ref());
            log.search.text = log.prefs.search_query.clone();
            if log.unavailable.is_none() {
                let recent = log.prefs.recent_file_name.clone();
                list(s, recent, true);
                restart_timer(s);
            }
        },
    );
}

pub(super) fn files_of(list: Vec<host_log::VrchatLogFileOutput>) -> Vec<File> {
    list.into_iter()
        .map(|file| File {
            name: file.file_name,
            modified: file.modified_at,
            size: file.size,
            latest: file.latest,
        })
        .collect()
}

/// The file to show: the preferred one, else the latest, else the first.
pub(super) fn choose(files: &[File], preferred: &str) -> String {
    files
        .iter()
        .find(|file| file.name == preferred)
        .or_else(|| files.iter().find(|file| file.latest))
        .or_else(|| files.first())
        .map(|file| file.name.clone())
        .unwrap_or_default()
}

/// Lists the files, then reads the chosen one when `read_it` or it changed.
pub(super) fn list(s: &mut State, preferred: String, read_it: bool) {
    log(s).listing = true;
    s.backend.blocking(
        "app__vrchat_log_files_list",
        |_| host_log::files_list().map(files_of).map_err(|e| e.to_string()),
        move |s, result, _tx| {
            let log = log(s);
            log.listing = false;
            match result {
                Ok(files) => {
                    let selected = choose(&files, &preferred);
                    let changed = selected != log.selected_file;
                    log.files = files;
                    if changed {
                        log.clear_entries();
                        log.selected_file = selected;
                    }
                    if changed || read_it {
                        read(s);
                    }
                }
                Err(error) => failed(s, "view.tools.vrchat_log.error_load_files", &error),
            }
        },
    );
}

pub fn refresh(s: &mut State) {
    let preferred = log(s).selected_file.clone();
    list(s, preferred, true);
}

pub(super) fn failed(s: &mut State, key: &str, detail: &str) {
    let message = if detail.trim().is_empty() {
        i18n::display(key)
    } else {
        format!("{} {detail}", i18n::display(key))
    };
    log(s).error = Some(message.clone());
    s.ui.toasts.error(message);
}

fn input(file: &str, prefs: &Prefs, offset: u32, limit: usize) -> VrchatLogEntriesReadInput {
    VrchatLogEntriesReadInput {
        file_name: file.to_owned(),
        offset: Some(offset),
        limit: u32::try_from(limit).ok(),
        query: query(prefs),
        query_case_sensitive: Some(prefs.search_case_sensitive),
        query_regex: Some(prefs.search_regex),
        levels: Some(prefs.levels.clone()),
        categories: (!prefs.categories.is_empty()).then(|| prefs.categories.clone()),
    }
}

pub(super) fn query(prefs: &Prefs) -> Option<String> {
    let query = prefs.search_query.trim();
    (!query.is_empty()).then(|| query.to_owned())
}

pub(super) fn entry(e: host_log::VrchatLogEntryOutput) -> Entry {
    Entry {
        file_name: e.file_name,
        line_number: i64::from(e.line_number),
        timestamp: e.timestamp,
        level: e.level,
        category: e.category,
        message: e.message,
        raw: Some(e.raw),
        continuation_lines: e.continuation_lines,
    }
}

fn counts(out: &VrchatLogEntriesReadOutput) -> Option<Vec<(String, u32)>> {
    out.level_counts
        .as_ref()
        .map(|list| list.iter().map(|it| (it.level.clone(), it.count)).collect())
}

/// The newest page of the selected file under the current filters.
pub(super) fn read(s: &mut State) {
    let log = log(s);
    log.generation += 1;
    log.tail = None;
    log.error = None;
    log.loading_older = false;
    log.selected.clear();
    // No level on means nothing to show, not every level.
    if log.selected_file.is_empty() || log.prefs.levels.is_empty() || log.bad_pattern() {
        log.entries = Arc::default();
        log.total = 0;
        log.level_counts.clear();
        log.older = None;
        log.loading = false;
        return;
    }
    log.loading = true;
    let (generation, file, prefs) =
        (log.generation, log.selected_file.clone(), log.prefs.clone());
    s.backend.blocking(
        "app__vrchat_log_entries_read",
        move |_| {
            let read = |offset, limit| {
                host_log::entries_read(input(&file, &prefs, offset, limit))
                    .map_err(|e| e.to_string())
            };
            let summary = read(0, 1)?;
            let start = summary.total_entries.saturating_sub(PAGE_LIMIT as u32);
            let page = if summary.total_entries == 0 { summary } else { read(start, PAGE_LIMIT)? };
            Ok::<_, String>((start, page))
        },
        move |s, result, tx| {
            let log = self::log(s);
            if log.generation != generation {
                return;
            }
            log.loading = false;
            match result {
                Ok((start, page)) => {
                    log.level_counts = counts(&page).unwrap_or_default();
                    log.total = page.total_entries as usize;
                    log.older = (start > 0).then_some(start);
                    log.tail = Some(Tail {
                        last_line: page.last_line_number,
                        size: page.file_size,
                        modified: page.file_modified_at,
                    });
                    let entries: Vec<Entry> = page.entries.into_iter().map(entry).collect();
                    log.categories = vrchatlog::merge_categories(&log.categories, &entries);
                    log.entries = Arc::new(entries);
                    if log.prefs.follow_latest {
                        tx.scroll_to_bottom_instant(LIST_KEY);
                    }
                }
                Err(error) => {
                    failed(s, "view.tools.vrchat_log.error_load_entries", &error);
                    list(s, String::new(), false);
                }
            }
        },
    );
}

/// The page of entries before the oldest loaded one.
pub fn read_older(s: &mut State) {
    let log = log(s);
    let Some(start) = log.older else { return };
    if log.loading_older {
        return;
    }
    let offset = start.saturating_sub(PAGE_LIMIT as u32);
    let limit = (start - offset) as usize;
    log.loading_older = true;
    let (generation, file, prefs) =
        (log.generation, log.selected_file.clone(), log.prefs.clone());
    s.backend.blocking(
        "app__vrchat_log_entries_read",
        move |_| {
            host_log::entries_read(input(&file, &prefs, offset, limit)).map_err(|e| e.to_string())
        },
        move |s, result, _tx| {
            let log = self::log(s);
            if log.generation != generation {
                return;
            }
            log.loading_older = false;
            match result {
                Ok(page) => {
                    if let Some(counts) = counts(&page) {
                        log.level_counts = counts;
                    }
                    log.total = page.total_entries as usize;
                    log.older = (offset > 0).then_some(offset);
                    let older: Vec<Entry> = page.entries.into_iter().map(entry).collect();
                    log.categories = vrchatlog::merge_categories(&log.categories, &older);
                    log.entries =
                        Arc::new(vrchatlog::merge_entries(&log.entries, &older, false));
                }
                Err(error) => failed(s, "view.tools.vrchat_log.error_load_entries", &error),
            }
        },
    );
}

