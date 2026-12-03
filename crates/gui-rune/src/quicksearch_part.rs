use super::*;

/// `accountKey`: the endpoint and user id, trimmed.
#[must_use]
pub fn account_key(endpoint: &str, user_id: &str) -> String {
    format!("[\"{}\",\"{}\"]", endpoint.trim(), user_id.trim())
}

/// The dialog's state: the query field and where it is.
#[derive(Clone, Debug)]
pub struct State {
    pub open: bool,
    pub query: TextEdit,
    pub normalized: String,
    /// The rows the dialog currently offers, at most [`RESULT_LIMIT`].
    pub results: Vec<Result>,
    pub history: Vec<HistoryEntry>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            query: TextEdit::default(),
            normalized: String::new(),
            results: Vec::new(),
            history: Vec::new(),
        }
    }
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

    /// Selecting a row remembers it and closes the dialog.
    pub fn select(&mut self, result: &Result) {
        let entry = HistoryEntry {
            id: result.id.clone(),
            kind: result.kind,
            name: result.name.clone(),
            image_url: result.image_url.clone(),
        };
        self.history = promote(&self.history, entry);
        self.close();
    }
}

pub(super) fn label(p: &Palette, key: &str, value: &str) -> El {
    text(value.to_owned())
        .key(key)
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

pub(super) fn result_row(p: &Palette, result: &Result, index: usize) -> El {
    let is_friend = result.kind == EntityType::Friend;
    let mut body = row()
        .key(format!("quick-search-result-{index}"))
        .role("option")
        .label(result.display())
        .w_full()
        .h(36.0)
        .px(space::S2)
        .items_center()
        .gap(space::S2)
        .radius(radius::SM)
        .fill(p.theme.card);
    body = body.child(
        el()
            .key(format!("quick-search-result-icon-{index}"))
            .size(24.0, 24.0)
            .radius(if is_friend { 12.0 } else { 4.0 })
            .fill(p.theme.control_off),
    );
    body = body.child(
        col()
            .grow(1.0)
            .child(
                text(result.display())
                    .key(format!("quick-search-result-name-{index}"))
                    .font(type_::BODY)
                    .color(p.theme.text),
            ),
    );
    if !result.subtitle.is_empty() {
        body = body.child(label(
            p,
            &format!("quick-search-result-subtitle-{index}"),
            &result.subtitle,
        ));
    }
    // A friend whose memo or note matched says so, as the web row does.
    if result.memo.is_empty() {
        // Nothing to add.
    } else {
        body = body.child(label(
            p,
            &format!("quick-search-result-memo-{index}"),
            &format!("Memo: {}", result.memo),
        ));
    }
    if !result.note.is_empty() {
        body = body.child(label(
            p,
            &format!("quick-search-result-note-{index}"),
            &format!("Note: {}", result.note),
        ));
    }
    body
}

/// The dialog body: the query field and the rows it offers.
#[must_use]
pub fn dialog(s: &crate::State, p: &Palette) -> El {
    let search = &s.quick_search;
    let mut list = col().key("quick-search-results").w_full().gap(1.0);
    if search.results.is_empty() {
        list = list.child(
            text(if shows_overview(&search.normalized) {
                "Recent".to_owned()
            } else {
                "No results".to_owned()
            })
            .key("quick-search-empty")
            .font(type_::LABEL)
            .color(p.theme.text_secondary),
        );
    }
    for (index, result) in search.results.iter().enumerate() {
        list = list.child(result_row(p, result, index));
    }
    col()
        .key("quick-search")
        .w_full()
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text("Quick search")
                .key("quick-search-title")
                .font(type_::TITLE)
                .color(p.theme.text),
        )
        .child(
            text_input(&search.query, TextStyle::new(14.0, 400.0))
                .key("quick-search-input")
                .single_line()
                .w_full()
                .padding(space::S2)
                .radius(radius::SM)
                .fill(p.theme.bg)
                .color(p.theme.text)
                .placeholder("Search friends, avatars, worlds, groups".to_owned(), p.theme.text_secondary)
                .on_input_change(|s: &mut crate::State, _tx: &mut rune::Tx| {
                    let pool = s.quick_search_pool.clone();
                    s.quick_search.refresh(&pool);
                })
                .on_edit(|s: &mut crate::State| &mut s.quick_search.query),
        )
        .child(list)
}

#[cfg(test)]
#[path = "quicksearch_tests.rs"]
mod tests;
