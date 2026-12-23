use super::*;

const PLAIN: Format = Format {
    columns: &["pick", "a", "b", "c", "go"],
    hideable: &["a", "b", "c"],
    sortable: &["a"],
    first: &["pick"],
    last: &["go"],
    complete_order: true,
    ..Format::DEFAULT
};

#[test]
fn pinned_columns_keep_the_edges() {
    let layout = Layout::parse(&PLAIN, Some(r#"{"columnOrder":["go","c","pick","zz"]}"#));
    assert_eq!(layout.order, ["pick", "c", "a", "b", "go"]);
    assert_eq!(layout.neighbour(&PLAIN, "c", -1), None);
    assert_eq!(layout.neighbour(&PLAIN, "c", 1).as_deref(), Some("a"));
    assert_eq!(layout.neighbour(&PLAIN, "go", -1), None);
}

#[test]
fn moving_skips_hidden_columns_and_the_last_shown_one_stays() {
    let mut layout = Layout::parse(&PLAIN, Some(r#"{"columnVisibility":{"b":false}}"#));
    layout.shift(&PLAIN, "c", -1);
    assert_eq!(layout.visible(&PLAIN), ["pick", "c", "a", "go"]);
    let only = Format { columns: &["a", "b"], hideable: &["a", "b"], ..Format::DEFAULT };
    let mut layout = Layout::default();
    layout.toggle(&only, "a");
    layout.toggle(&only, "b");
    assert_eq!(layout.visible(&only), ["b"]);
}

#[test]
fn only_merged_entries_keep_what_else_is_stored() {
    let stored = Some(r#"{"pageSize":50,"other":1}"#);
    let written = Layout::default().write(&Format { merge: true, ..PLAIN }, stored);
    assert!(written.contains(r#""other":1"#) && written.contains(r#""pageSize":50"#));
    assert!(!Layout::default().write(&PLAIN, stored).contains("other"));
}
