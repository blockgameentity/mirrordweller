//! One list of entries: what it asked for, what came back, and the live
//! entries merged on top.

use vrcx_0_contracts::feed::FeedCursorInput;

use super::query::{PAGE_SIZE, Page, Query};
use super::row::{Row, last_cursor};
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Stream {
    pub query: Query,
    /// Newest first.
    pub rows: Vec<Row>,
    pub load: Load,
    /// Bumped on every reload, so a late answer is dropped.
    pub generation: u64,
    /// Bumped when rows change, for the virtual list's keys.
    pub revision: u64,
    pub cursor: Option<FeedCursorInput>,
    pub has_more: bool,
    pub loading_older: bool,
    /// Older pages pushed the newest rows out of the window.
    pub dropped_latest: bool,
    pub max_sequence: i64,
    /// The newest rows are on screen.
    pub at_top: bool,
    pub new_count: usize,
}

/// Something the runtime added or corrected since the app started.
#[derive(Debug, Clone)]
pub enum Delta {
    Add(Box<Row>),
    Fix { id: String, display_name: String, world_name: String },
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_rows: usize,
    pub persistence_disabled: bool,
}

impl Stream {
    /// Starts over for `query`, returning the generation the answer must carry.
    pub fn restart(&mut self, query: Query) -> u64 {
        let generation = self.generation + 1;
        let revision = self.revision + 1;
        *self = Self {
            query,
            load: Load::Loading,
            generation,
            revision,
            at_top: true,
            ..Self::default()
        };
        generation
    }

    pub fn land(&mut self, page: Page, limits: Limits, replay: &[(i64, Delta)]) {
        self.rows = page.rows;
        self.cursor = page.cursor;
        self.has_more = page.has_more && !limits.persistence_disabled;
        self.max_sequence = page.max_sequence;
        self.load = Load::Ready;
        self.revision += 1;
        if !self.query.is_search() {
            for (sequence, delta) in replay {
                self.apply(*sequence, delta, limits);
            }
            self.trim_oldest(limits);
        }
        self.new_count = 0;
    }

    pub fn fail(&mut self, error: String) {
        self.rows.clear();
        self.load = Load::Failed(error);
        self.revision += 1;
    }

    pub fn apply(&mut self, sequence: i64, delta: &Delta, limits: Limits) {
        if self.load != Load::Ready || self.query.is_search() || sequence <= self.max_sequence {
            return;
        }
        self.max_sequence = sequence;
        match delta {
            Delta::Add(row) => {
                if !self.query.matches(row) {
                    return;
                }
                let key = row.content_key();
                let before = self.rows.len();
                self.rows.retain(|old| old.content_key() != key);
                if before == self.rows.len() && !self.at_top {
                    self.new_count += 1;
                }
                self.rows.insert(0, Row::clone(row));
                if self.at_top && !self.dropped_latest {
                    self.trim_oldest(limits);
                }
                self.revision += 1;
            }
            Delta::Fix { id, display_name, world_name } => {
                self.correct(id, display_name, world_name);
            }
        }
    }

    pub fn correct(&mut self, id: &str, display_name: &str, world_name: &str) {
        for row in &mut self.rows {
            if row.correction_id() == id {
                if !display_name.is_empty() {
                    display_name.clone_into(&mut row.display_name);
                }
                if !world_name.is_empty() {
                    world_name.clone_into(&mut row.world_name);
                }
                self.revision += 1;
            }
        }
    }

    fn trim_oldest(&mut self, limits: Limits) {
        if self.rows.len() > limits.max_rows.max(PAGE_SIZE) {
            self.rows.truncate(limits.max_rows.max(PAGE_SIZE));
            self.cursor = last_cursor(&self.rows);
            self.has_more = !limits.persistence_disabled && self.cursor.is_some();
        }
    }

    /// The cursor to fetch from, when it is worth fetching.
    pub fn wants_older(&self, limits: Limits) -> Option<FeedCursorInput> {
        let ready = self.load == Load::Ready
            && self.has_more
            && !self.loading_older
            && !limits.persistence_disabled
            && !self.query.is_search();
        ready.then(|| self.cursor.clone()).flatten()
    }

    pub fn append(&mut self, rows: Vec<Row>, limits: Limits) {
        self.loading_older = false;
        self.cursor = last_cursor(&rows);
        self.has_more = self.cursor.is_some() && rows.len() >= PAGE_SIZE;
        let seen: std::collections::HashSet<String> = self.rows.iter().map(Row::id).collect();
        self.rows.extend(rows.into_iter().filter(|row| !seen.contains(&row.id())));
        let max = limits.max_rows.max(PAGE_SIZE);
        if self.rows.len() > max {
            self.rows.drain(..self.rows.len() - max);
            self.dropped_latest = true;
        }
        self.revision += 1;
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;
