//! Host calls that trust their caller to have checked the path. The interface
//! makes the check in the same function, before the call.

use std::collections::BTreeSet;

use crate::gui_sources::{enclosing_function, occurrences, production_sources, Source};

/// (call that does not check its path, the check it needs)
const UNCHECKED_CALLS: &[(&str, &str)] = &[
    (".metadata_json(", "ensure_read_allowed("),
    (".extra_data(", "ensure_read_allowed("),
    (".ensure_thumbnail(", "ensure_read_allowed("),
    (".add_metadata(", "ensure_write_allowed("),
    (".delete_metadata(", "ensure_write_allowed("),
    (".game_log_import(", "ensure_host_read_allowed("),
    ("open_folder_and_select_item(", "ensure_host_read_allowed("),
    ("open_ugc_photos_folder(", "ensure_host_read_allowed("),
];

/// (file, function, call): unchecked today. The paths come from app state rather
/// than a text field, but nothing re-checks them. Predates this rule.
const EXCEPTIONS: &[(&str, &str, &str)] = &[
    (
        "features/activity/journey_load.rs",
        "decode",
        ".ensure_thumbnail(",
    ),
    (
        "features/avatarview/actions.rs",
        "open_cache",
        "open_folder_and_select_item(",
    ),
    (
        "features/media/actions.rs",
        "open_folder",
        "open_folder_and_select_item(",
    ),
    (
        "features/themes/background.rs",
        "show_in_folder",
        "open_folder_and_select_item(",
    ),
    (
        "features/worldview/assets.rs",
        "open_folder",
        "open_folder_and_select_item(",
    ),
];

fn unchecked_calls(source: &Source) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for (call, check) in UNCHECKED_CALLS {
        for index in occurrences(&source.code, call) {
            if source.code[..index].ends_with("fn ") {
                continue;
            }
            let (function, start) = enclosing_function(&source.code, index).unwrap_or(("", 0));
            if occurrences(&source.code[start..index], check).is_empty() {
                found.push((source.file.clone(), function.to_string(), call.to_string()));
            }
        }
    }
    found
}

#[test]
fn gui_checks_paths_before_unchecked_host_calls() {
    let found: BTreeSet<_> = production_sources()
        .iter()
        .flat_map(unchecked_calls)
        .collect();
    let allowed: BTreeSet<_> = EXCEPTIONS
        .iter()
        .map(|(file, function, call)| (file.to_string(), function.to_string(), call.to_string()))
        .collect();
    let unlisted: Vec<_> = found.difference(&allowed).collect();
    let stale: Vec<_> = allowed.difference(&found).collect();
    assert!(
        unlisted.is_empty() && stale.is_empty(),
        "check the path before the call.\nunchecked: {unlisted:#?}\nstale exceptions: {stale:#?}"
    );
}

#[test]
fn an_unchecked_path_call_is_reported() {
    let source = Source::new(
        "x.rs",
        "fn good(p: &str) { s.ensure_read_allowed(p)?; s.ensure_thumbnail(p); }\n\
         fn late(p: &str) { s.ensure_thumbnail(p); s.ensure_read_allowed(p); }\n\
         fn wrong(p: &str) { s.ensure_read_allowed(p); s.delete_metadata(p); }",
    );
    let functions: Vec<String> = unchecked_calls(&source)
        .into_iter()
        .map(|(_, function, _)| function)
        .collect();
    assert_eq!(functions, ["late", "wrong"]);
}
