use super::*;

/// The dialog's state: the query field and where it is.
#[derive(Clone, Debug)]
#[derive(Default)]
pub struct State {
    pub open: bool,
    pub query: TextEdit,
    pub normalized: String,
    /// The rows the dialog currently offers, at most [`RESULT_LIMIT`].
    pub results: Vec<Result>,
    pub history: Vec<HistoryEntry>,
}


impl State {
    /// Opens the dialog, keeping whatever the query was.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes it and clears the query, as the web dialog does.
    pub fn close(&mut self) {
        self.open = false;
        self.query = TextEdit::default();
        self.normalized.clear();
        self.results.clear();
    }

    /// Recomputes the normalized query and the results from `pool`.
    pub fn refresh(&mut self, pool: &[Result]) {
        self.normalized = normalize_query(&self.query.text);
        self.results = if shows_overview(&self.normalized) {
            self.history.iter().map(HistoryEntry::to_result).collect()
        } else {
            filter_results(pool, &self.normalized, RESULT_LIMIT)
        };
    }

}

#[cfg(test)]
#[path = "quicksearch_tests.rs"]
mod tests;
