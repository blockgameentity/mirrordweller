//! Tests moved out of `friends.rs` so both files stay inside the
//! 400-line cap.

use super::*;

use serde_json::json;


#[test]
fn language_rows_and_status_descriptions() {
    let shaped = json!({
        "profileLanguageTags": [
            { "name": "English", "value": "EN" },
            { "name": "  ", "value": "X" },
            { "name": "Japanese", "value": "JA" }
        ],
        "statusDescription": "  hi  "
    });
    assert_eq!(
        language_rows(Some(&shaped)),
        vec![
            ("English".to_owned(), "EN".to_owned()),
            ("Japanese".to_owned(), "JA".to_owned()),
        ]
    );
    assert!(language_rows(None).is_empty());
    assert!(language_rows(Some(&json!({}))).is_empty());
}

