use std::collections::HashSet;

use super::*;

fn folder(path: &str, parent: Option<&str>, count: u32, at: i64) -> ScreenshotFolderInfo {
    ScreenshotFolderInfo {
        path: path.into(),
        parent_path: parent.map(Into::into),
        name: file_name(path).into(),
        image_count: count,
        total_image_count: count,
        latest_modified_at: Some(at),
    }
}

fn tree() -> ScreenshotFolderTree {
    ScreenshotFolderTree {
        root_path: "/p".into(),
        folders: vec![
            folder("/p", None, 0, 0),
            folder("/p/2026-11", Some("/p"), 3, 1),
            folder("/p/2026-12", Some("/p"), 2, 9),
            folder("/p/2025-12", Some("/p"), 1, 2),
        ],
    }
}

#[test]
fn months_of_a_year_group_and_the_selected_branch_is_open() {
    let rows = folder_rows(&tree(), "/p/2026-11", &HashSet::new());
    let names: Vec<_> = rows.iter().map(|row| (row.name.as_str(), row.depth)).collect();
    assert_eq!(names, [("p", 0), ("2026", 1), ("2026-12", 2), ("2026-11", 2), ("2025-12", 1)]);
    assert_eq!(rows[1].count, 5);
}

#[test]
fn a_folder_that_is_gone_falls_back_to_the_newest() {
    assert_eq!(resolve_folder(&tree(), &["/gone"]), "/p/2026-12");
    assert_eq!(resolve_folder(&tree(), &["", FAVORITES]), FAVORITES);
}

#[test]
fn shift_selects_the_run_and_pressing_again_clears_it() {
    let keys = ["a", "b", "c", "d"];
    let (mut selected, mut anchor) = (Vec::new(), None);
    select(&mut selected, &mut anchor, &keys, "b", false);
    select(&mut selected, &mut anchor, &keys, "d", true);
    assert_eq!(selected, ["b", "c", "d"]);
    select(&mut selected, &mut anchor, &keys, "c", false);
    assert_eq!(selected, ["b", "d"]);
}

#[test]
fn the_end_day_of_a_search_is_included() {
    let scope = Scope {
        date_from: "2026-01-02".into(),
        date_to: "2026-01-02".into(),
        ..Scope::default()
    };
    let filter = scope.filter();
    assert_eq!(filter.to_ms.zip(filter.from_ms).map(|(to, from)| to - from), Some(86_400_000));
    assert_eq!(Scope::from_filter(&filter), scope);
}
