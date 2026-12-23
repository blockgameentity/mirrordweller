//! The VRChat log viewer's state, filters and selection.

mod follow;
mod load;
mod rows;
pub mod view;

use std::collections::BTreeSet;
use std::sync::Arc;

use rune::{PointerPress, TextEdit, Tx};

pub use load::visible;
use crate::i18n;
use crate::state::State;
use crate::vrchatlog::{self, Entry, Matcher, Prefs};

/// React kept the viewer's filters under this key.
pub const PREFS_KEY: &str = "VRCX_0_VrchatLogViewerPrefs";
pub const LIST_KEY: &str = "vrchat-log-list";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub modified: Option<String>,
    pub size: u64,
    pub latest: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Log {
    pub prefs: Prefs,
    pub search: TextEdit,
    pub files: Vec<File>,
    pub selected_file: String,
    pub entries: Arc<Vec<Entry>>,
    pub selected: BTreeSet<i64>,
    pub categories: Vec<String>,
    pub level_counts: Vec<(String, u32)>,
    pub total: usize,
    /// Where the oldest loaded entry sits, when older ones exist.
    pub older: Option<u32>,
    pub loading: bool,
    pub loading_older: bool,
    pub listing: bool,
    pub error: Option<String>,
    /// Why this machine has no log to show.
    pub unavailable: Option<String>,
    pub width: f32,
    /// Where a right click happened, and on which line.
    pub menu: Option<(i64, PointerPress)>,
    /// The end of the file as last read; `None` until a first read succeeds.
    tail: Option<load::Tail>,
    tail_busy: bool,
    generation: u64,
    timer: u64,
    typing: u64,
    visible: bool,
}

pub(super) fn log(s: &mut State) -> &mut Log {
    &mut s.features.tools.log
}

impl Log {
    pub fn matcher(&self) -> Option<Matcher> {
        let p = &self.prefs;
        Matcher::build(&p.search_query, p.search_case_sensitive, p.search_regex)
    }

    /// What is wrong with a regular expression that does not compile.
    pub fn bad_pattern(&self) -> bool {
        self.prefs.search_regex
            && !self.prefs.search_query.trim().is_empty()
            && self.matcher().is_none()
    }

    pub fn all_selected(&self) -> bool {
        !self.entries.is_empty() && self.selected.len() >= self.entries.len()
    }

    /// The categories offered: the ones seen, and any still filtered on.
    pub fn category_options(&self) -> Vec<String> {
        let mut out = self.categories.clone();
        for category in &self.prefs.categories {
            if !out.contains(category) {
                out.insert(0, category.clone());
            }
        }
        out
    }

    /// The selected entries as text, oldest first.
    pub fn selected_text(&self) -> String {
        let chosen = self.entries.iter().filter(|e| self.selected.contains(&e.line_number));
        chosen.map(vrchatlog::entry_text).collect::<Vec<_>>().join("\n\n")
    }
}

pub(super) fn save_prefs(s: &mut State) {
    let prefs = &s.features.tools.log.prefs;
    let value = prefs.to_json().to_string();
    s.backend.send("storage_set", move |host| async move {
        host.storage_set(PREFS_KEY.to_owned(), value);
        Ok::<_, String>(())
    });
}

/// A filter changed: remember it and read the file again from its end.
fn filtered(s: &mut State) {
    save_prefs(s);
    load::read(s);
}

pub fn toggle_level(s: &mut State, level: &str) {
    let levels = &mut log(s).prefs.levels;
    let on = levels.iter().any(|it| it == level);
    let next: Vec<String> = vrchatlog::LEVELS
        .iter()
        .filter(|it| if **it == level { !on } else { levels.iter().any(|l| l == *it) })
        .map(|it| (*it).to_owned())
        .collect();
    *levels = next;
    filtered(s);
}

pub fn toggle_category(s: &mut State, category: &str) {
    let categories = &mut log(s).prefs.categories;
    match categories.iter().position(|it| it == category) {
        Some(at) => {
            categories.remove(at);
        }
        None => {
            categories.push(category.to_owned());
            categories.sort_by_key(|it| it.to_lowercase());
        }
    }
    filtered(s);
}

pub fn clear_categories(s: &mut State) {
    log(s).prefs.categories.clear();
    filtered(s);
}

pub fn toggle_case(s: &mut State) {
    let prefs = &mut log(s).prefs;
    prefs.search_case_sensitive = !prefs.search_case_sensitive;
    filtered(s);
}

pub fn toggle_regex(s: &mut State) {
    let prefs = &mut log(s).prefs;
    prefs.search_regex = !prefs.search_regex;
    filtered(s);
}

pub fn set_follow(s: &mut State, on: bool, tx: &mut Tx) {
    log(s).prefs.follow_latest = on;
    save_prefs(s);
    if on {
        tx.scroll_to_bottom(LIST_KEY);
    }
    follow::restart_timer(s);
}

pub fn pick_file(s: &mut State, name: &str) {
    s.ui.open = None;
    let log = log(s);
    if log.selected_file == name {
        return;
    }
    log.selected_file = name.to_owned();
    log.prefs.recent_file_name = name.to_owned();
    log.clear_entries();
    save_prefs(s);
    load::read(s);
}

pub fn toggle_line(s: &mut State, line: i64) {
    let selected = &mut log(s).selected;
    if !selected.remove(&line) {
        selected.insert(line);
    }
}

pub fn toggle_all(s: &mut State) {
    let log = log(s);
    log.selected = if log.all_selected() {
        BTreeSet::new()
    } else {
        log.entries.iter().map(|e| e.line_number).collect()
    };
}

pub fn copy(s: &mut State, text: String, tx: &mut Tx) {
    s.ui.open = None;
    if !text.trim().is_empty() {
        tx.copy(text);
        s.ui.toasts.success(i18n::display("view.tools.vrchat_log.copied"));
    }
}

impl Log {
    fn clear_entries(&mut self) {
        self.entries = Arc::default();
        self.selected.clear();
        self.categories.clear();
        self.level_counts.clear();
        self.total = 0;
        self.older = None;
        self.tail = None;
    }
}

mod demo;
pub use demo::demo;

#[cfg(test)]
mod tests;
