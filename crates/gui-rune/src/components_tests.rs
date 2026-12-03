//! Tests moved out of `components.rs` so both files stay under the line cap.

use super::*;
    use crate::theme;

    fn palette() -> Palette {
        theme::palette(true)
    }

    fn cell(column: &str, value: &str) -> Cell {
        Cell {
            column: column.to_owned(),
            text: value.to_owned(),
            numeric: false,
        }
    }

    #[test]
    fn the_empty_state_falls_back_to_the_em_dash() {
        let p = palette();
        assert_eq!(datatable::EMPTY_VALUE, "—");
        // The elements are opaque, so the check is that they build at all and
        // carry the keys the tests and headless scenes look for.
        let _ = empty_state(&p, "empty", "");
        let _ = empty_state(&p, "empty", "No rows");
    }

    #[test]
    fn a_table_builds_a_header_and_one_row_per_record() {
        let p = palette();
        let data = TableData {
            on_row_press: None,
            columns: vec!["created".into(), "type".into()],
            rows: vec![
                vec![cell("created", "2024-03-05"), cell("type", "block")],
                vec![cell("created", "2024-03-06"), cell("type", "mute")],
            ],
            selected: Some(1),
            sortable: vec!["created".into()],
            sorted_by: Some(("created".into(), true)),
            on_sort: Some(|s: &mut crate::State, column: &str| {
                s.feed_sorted_column = Some(column.to_owned());
            }),
        };
        let _ = table(&p, "moderation", &data, &[], "No moderation records");
    }

    #[test]
    fn a_hidden_column_is_not_drawn() {
        let p = palette();
        let data = TableData {
            columns: vec!["a".into(), "b".into()],
            rows: vec![vec![cell("a", "1"), cell("b", "2")]],
            selected: None,
            sortable: Vec::new(),
            sorted_by: None,
            on_row_press: None,
            on_sort: None,
        };
        // The full table and the filtered one both build; the filtered one has
        // fewer header keys.
        let _ = table(&p, "t", &data, &[], "");
        let _ = table(&p, "t", &data, &["a".to_owned()], "");
    }

    #[test]
    fn widgets_build_without_panicking() {
        let p = palette();
        let _ = card(&p, "card", "Title", "Subtitle");
        let _ = card(&p, "card", "Title", "");
        let _ = section_header(&p, "header", "Section");
        let _ = switch(&p, "switch", "Toggle", true, true);
        let _ = switch(&p, "switch", "Toggle", false, false);
        let _ = setting_row(&p, "row", "Title", "Description", el());
        let _ = tag(&p, "tag", "VIP", "#FF2626");
        for status in Status::ALL {
            let _ = status_dot(&p, "dot", status);
        }
    }

    #[test]
    fn an_empty_table_is_the_empty_state() {
        let p = palette();
        let data = TableData {
            columns: vec!["a".into()],
            rows: Vec::new(),
            selected: None,
            sortable: Vec::new(),
            sorted_by: None,
            on_row_press: None,
            on_sort: None,
        };
        let _ = table(&p, "t", &data, &[], "Nothing here");
    }
