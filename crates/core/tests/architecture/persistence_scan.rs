//! Which persistence items a source file names, through any `use` shape.

use crate::support::identifier_end;

pub(crate) fn persistence_leaves(source: &str) -> Vec<String> {
    const CRATE_PATH: &str = "vrcx_0_persistence::";
    let mut leaves = Vec::new();
    for (index, _) in source.match_indices(CRATE_PATH) {
        if source[..index]
            .ends_with(|character: char| character == '_' || character.is_alphanumeric())
        {
            continue;
        }
        let mut rest = &source[index + CRATE_PATH.len()..];
        collect_path_leaves(&mut rest, "", &mut leaves);
    }
    leaves
}

fn collect_path_leaves(rest: &mut &str, prefix: &str, leaves: &mut Vec<String>) {
    *rest = rest.trim_start();
    if let Some(group) = rest.strip_prefix('{') {
        *rest = group;
        loop {
            *rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix('}') {
                *rest = after;
                return;
            }
            let before = rest.len();
            collect_path_leaves(rest, prefix, leaves);
            *rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix(',') {
                *rest = after;
            } else if rest.len() == before || !rest.starts_with('}') {
                return;
            }
        }
    }
    let end = identifier_end(rest);
    if end == 0 {
        return;
    }
    let segment = &rest[..end];
    *rest = &rest[end..];
    let path = match (prefix.is_empty(), segment) {
        (_, "self") => prefix.to_string(),
        (true, _) => segment.to_string(),
        (false, _) => format!("{prefix}::{segment}"),
    };
    if let Some(after) = rest.strip_prefix("::") {
        *rest = after;
        collect_path_leaves(rest, &path, leaves);
        return;
    }
    if let Some(alias) = rest
        .trim_start()
        .strip_prefix("as")
        .filter(|after| after.starts_with(char::is_whitespace))
    {
        let alias = alias.trim_start();
        *rest = &alias[identifier_end(alias)..];
    }
    if !path.is_empty() {
        leaves.push(path);
    }
}

#[test]
fn persistence_leaves_expand_nested_use_groups() {
    let source = "use vrcx_0_persistence::{\n    favorites,\n    config::ConfigRepository,\n    activity::{self, activity_self_caches_invalidate},\n    DatabaseService,\n};";
    assert_eq!(
        persistence_leaves(source),
        [
            "favorites",
            "config::ConfigRepository",
            "activity",
            "activity::activity_self_caches_invalidate",
            "DatabaseService",
        ]
    );
}

#[test]
fn persistence_leaves_take_the_path_before_an_alias() {
    let source = "use vrcx_0_persistence::config as config_store;\nuse vrcx_0_persistence::{game_log as log, DatabaseService};";
    assert_eq!(
        persistence_leaves(source),
        ["config", "game_log", "DatabaseService"]
    );
}

#[test]
fn persistence_leaves_include_inline_qualified_calls() {
    let source = "if vrcx_0_persistence::config::get_bool(&self.db, \"gameLogDisabled\", false)? {}\nlet cache: OnceLock<vrcx_0_persistence::screenshot_cache::MetadataCacheDb> = OnceLock::new();\nlet my_vrcx_0_persistence::ignored = ();";
    assert_eq!(
        persistence_leaves(source),
        ["config::get_bool", "screenshot_cache::MetadataCacheDb"]
    );
}
