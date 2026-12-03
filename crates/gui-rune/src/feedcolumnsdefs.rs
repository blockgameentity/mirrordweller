//! `useFeedColumns`, ported from
//! `src/features/feed/components/FeedColumns.tsx`.
//!
//! The feed table's five columns, in declaration order, with the sizes the
//! component gives them. `searchMode` widens the date column; the expander is
//! fixed, unsortable and unhidable.

/// One column of the feed table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    /// `id`, which is also the key a persisted layout stores.
    pub id: &'static str,
    /// The `table.feed.*` key the header shows.
    pub label_key: &'static str,
    /// The width `size` gives it; the detail column stretches instead.
    pub size: Option<f32>,
    /// The `minSize`.
    pub min_size: f32,
    /// Whether the column can be resized.
    pub resizable: bool,
    /// Whether its header sorts.
    pub sortable: bool,
    /// Whether the view menu can hide it.
    pub hideable: bool,
    /// Whether the column takes the leftover width.
    pub stretch: bool,
}

/// `useFeedColumns`: the five columns, in order.
#[must_use]
pub fn columns(search_mode: bool) -> Vec<Column> {
    vec![
        // `ExpanderCell`: the chevron that opens the diff row.
        Column {
            id: "expander",
            label_key: "",
            size: Some(40.0),
            min_size: 40.0,
            resizable: false,
            sortable: false,
            hideable: false,
            stretch: false,
        },
        // `DateCell`: `TimestampText`, 96 wide, or 150 while searching.
        Column {
            id: "created_at",
            label_key: "table.feed.date",
            size: Some(if search_mode { 150.0 } else { 96.0 }),
            min_size: 0.0,
            resizable: true,
            sortable: true,
            hideable: true,
            stretch: false,
        },
        // `UserCell`: `FeedUserLink`.
        Column {
            id: "displayName",
            label_key: "table.feed.user",
            size: Some(180.0),
            min_size: 0.0,
            resizable: true,
            sortable: true,
            hideable: true,
            stretch: false,
        },
        // `FeedTypeIndicator`.
        Column {
            id: "type",
            label_key: "table.feed.type",
            size: None,
            min_size: 0.0,
            resizable: true,
            sortable: true,
            hideable: true,
            stretch: false,
        },
        // `FeedDetailCell`, which takes the remaining width.
        Column {
            id: "detail",
            label_key: "table.feed.detail",
            size: None,
            min_size: 100.0,
            resizable: true,
            sortable: false,
            hideable: true,
            stretch: true,
        },
    ]
}

/// The columns the view menu can toggle, in order: everything with
/// `enableHiding !== false`, which excludes only the expander.
#[must_use]
pub fn toggleable(search_mode: bool) -> Vec<(&'static str, &'static str)> {
    columns(search_mode)
        .into_iter()
        .filter(|column| column.hideable)
        .map(|column| (column.id, column.label_key))
        .collect()
}

/// The widths a persisted layout resizes to, keyed by column id.
#[must_use]
pub fn default_sizing(search_mode: bool) -> Vec<(String, f32)> {
    columns(search_mode)
        .into_iter()
        .filter_map(|column| column.size.map(|size| (column.id.to_owned(), size)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_are_in_declaration_order() {
        let ids: Vec<&str> = columns(false).iter().map(|column| column.id).collect();
        assert_eq!(
            ids,
            vec!["expander", "created_at", "displayName", "type", "detail"]
        );
    }

    #[test]
    fn the_date_column_widens_while_searching() {
        let find = |search_mode: bool| {
            columns(search_mode)
                .into_iter()
                .find(|column| column.id == "created_at")
                .expect("declared")
        };
        assert_eq!(find(false).size, Some(96.0));
        assert_eq!(find(true).size, Some(150.0));
    }

    #[test]
    fn the_expander_cannot_be_hidden_or_sorted() {
        let expander = columns(false).remove(0);
        assert!(!expander.hideable);
        assert!(!expander.sortable);
        assert!(!expander.resizable);
        assert_eq!(expander.size, Some(40.0));
        assert_eq!(toggleable(false).len(), 4);
        assert!(toggleable(false).iter().all(|(id, _)| *id != "expander"));
    }

    #[test]
    fn the_detail_column_stretches_and_does_not_sort() {
        let detail = columns(false).pop().expect("declared");
        assert_eq!(detail.id, "detail");
        assert!(detail.stretch);
        assert!(!detail.sortable);
        assert_eq!(detail.min_size, 100.0);
        assert_eq!(detail.size, None);
    }

    #[test]
    fn the_sizing_covers_only_the_sized_columns() {
        let sizing = default_sizing(false);
        assert_eq!(
            sizing,
            vec![
                ("expander".to_owned(), 40.0),
                ("created_at".to_owned(), 96.0),
                ("displayName".to_owned(), 180.0),
            ]
        );
    }
}
