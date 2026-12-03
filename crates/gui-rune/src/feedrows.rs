//! The feed table's sort and roster helpers, from
//! `src/features/feed/feedTableRows.ts` and the shell's friend roster.

use crate::state::State;

/// `getFeedTableSortValue`: the value a column sorts on, so a header orders
/// exactly what its cell shows.
#[must_use]
pub fn sort_value(row: &crate::state::EntryRow, column: &str) -> String {
    match column {
        "created_at" => row.meta.clone(),
        "displayName" => row.primary.clone(),
        "type" => row.kind.clone(),
        _ => row.secondary.clone(),
    }
}

/// `sortFeedTableRows`: the rows in the sorted order, untouched when no
/// sortable column is active.
#[must_use]
pub fn sorted_rows<'a>(
    rows: &'a [crate::state::EntryRow],
    column: Option<&str>,
    descending: bool,
) -> Vec<&'a crate::state::EntryRow> {
    let mut out: Vec<&crate::state::EntryRow> = rows.iter().collect();
    let Some(column) = column.filter(|column| matches!(*column, "created_at" | "type" | "displayName"))
    else {
        return out;
    };
    out.sort_by(|left, right| {
        let ordering = sort_value(left, column).cmp(&sort_value(right, column));
        if descending {
            ordering.reverse()
        } else {
            ordering
        }
    });
    out
}

/// The friends the search box offers, from the roster the shell hydrated.
#[must_use]
pub fn roster(s: &State) -> Vec<crate::feedsearch::Candidate> {
    s.friends
        .iter()
        .map(|friend| crate::feedsearch::Candidate {
            user_id: friend.id.clone(),
            display_name: friend.display_name.clone(),
        })
        .collect()
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::EntryRow;

    fn row(name: &str, kind: &str, created: &str) -> EntryRow {
        EntryRow {
            primary: name.to_owned(),
            secondary: format!("{name} detail"),
            meta: created.to_owned(),
            kind: kind.to_owned(),
        }
    }

    #[test]
    fn an_inactive_sort_leaves_the_order_alone() {
        let rows = vec![row("b", "GPS", "2"), row("a", "Bio", "1")];
        let names: Vec<String> = sorted_rows(&rows, None, false)
            .iter()
            .map(|row| row.primary.clone())
            .collect();
        assert_eq!(names, vec!["b".to_owned(), "a".to_owned()]);
        // A column that is not sortable is the same as no sort at all.
        let names: Vec<String> = sorted_rows(&rows, Some("detail"), false)
            .iter()
            .map(|row| row.primary.clone())
            .collect();
        assert_eq!(names, vec!["b".to_owned(), "a".to_owned()]);
    }

    #[test]
    fn each_sortable_column_sorts_the_value_its_cell_shows() {
        let rows = vec![
            row("bob", "GPS", "2024-03-05"),
            row("ada", "Online", "2024-03-01"),
        ];
        let first = |column: &str, descending: bool| {
            sorted_rows(&rows, Some(column), descending)[0].primary.clone()
        };
        assert_eq!(first("displayName", false), "ada");
        assert_eq!(first("displayName", true), "bob");
        assert_eq!(first("created_at", false), "ada");
        assert_eq!(first("created_at", true), "bob");
        // The type column reads the record's kind, not its text.
        assert_eq!(first("type", false), "bob");
    }

    #[test]
    fn an_empty_table_sorts_to_nothing() {
        assert!(sorted_rows(&[], Some("displayName"), false).is_empty());
    }
}
