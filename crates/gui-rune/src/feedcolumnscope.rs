//! `describeFeedColumnScope` and the manager dialog's scope helpers, ported from
//! `src/features/feed/feedColumnScope.ts` and `FeedColumnsManagerDialog.tsx`.

use super::*;

/// The labels `describeFeedColumnScope` needs, already resolved: the manager
/// passes `t()` for each of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopeLabels {
    pub all_favorites: String,
    pub all_friends: String,
    pub excluded_all_favorites: String,
}

impl ScopeLabels {
    /// The `view.feed.columns.*` keys, in the order the manager reads them.
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            all_favorites: "view.feed.columns.all_favorites".to_owned(),
            all_friends: "view.feed.columns.all_friends".to_owned(),
            excluded_all_favorites: "view.feed.columns.except_all_favorites".to_owned(),
        }
    }

    /// `groupCountLabel(count)`: `view.feed.columns.groups_count`.
    #[must_use]
    pub fn groups(count: usize) -> String {
        format!("view.feed.columns.groups_count={count}")
    }

    /// `excludedGroupCountLabel(count)`.
    #[must_use]
    pub fn excluded_groups(count: usize) -> String {
        format!("view.feed.columns.except_groups_count={count}")
    }

    /// `typeLabel(type)`: `view.feed.filters.{type}`.
    #[must_use]
    pub fn type_label(kind: &str) -> String {
        format!("view.feed.filters.{kind}")
    }
}

/// `describeFeedColumnScope`: the scope, the exclusion and the types, joined by
/// a middle dot with the empty parts dropped.
#[must_use]
pub fn describe_column(column: &Column, labels: &ScopeLabels) -> String {
    let scope = if column.config.friend_scope.kind == "favorites" {
        match &column.config.friend_scope.group_keys {
            Some(GroupSelection::All) | None => labels.all_favorites.clone(),
            Some(GroupSelection::Groups(keys)) => ScopeLabels::groups(keys.len()),
        }
    } else {
        labels.all_friends.clone()
    };
    let exclusion = match &column.config.friend_scope.excluded_favorite_group_keys {
        Some(GroupSelection::All) => labels.excluded_all_favorites.clone(),
        Some(GroupSelection::Groups(keys)) if !keys.is_empty() => {
            ScopeLabels::excluded_groups(keys.len())
        }
        _ => String::new(),
    };
    let types = column
        .config
        .feed_types
        .iter()
        .map(|kind| ScopeLabels::type_label(kind))
        .collect::<Vec<String>>()
        .join(", ");
    [scope, exclusion, types]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<String>>()
        .join(" · ")
}

/// `copyFeedColumnExclusion`: the picked scope with the previous exclusion
/// carried over, so changing the scope never silently clears the exclusion.
#[must_use]
pub fn copy_exclusion(previous: &FriendScope, scope: FriendScope) -> FriendScope {
    FriendScope {
        kind: scope.kind,
        group_keys: scope.group_keys,
        excluded_favorite_group_keys: previous.excluded_favorite_group_keys.clone(),
    }
}

/// `SCOPE_OPTIONS`: the three choices the scope picker offers.
pub const SCOPE_OPTIONS: [(&str, &str); 3] = [
    ("all", "view.feed.columns.all_friends"),
    ("favorites-all", "view.feed.columns.all_favorites"),
    ("favorites-selected", "view.feed.columns.selected_favorites"),
];

/// The exclusion picker's three choices, in the order the dialog lists them.
pub const EXCLUSION_OPTIONS: [(&str, &str); 3] = [
    ("exclude-none", "view.feed.columns.exclude_none"),
    ("exclude-all", "view.feed.columns.exclude_all_favorites"),
    ("exclude-selected", "view.feed.columns.exclude_selected_favorites"),
];

/// The dialog's own labels, in reading order: the title, the rail heading, the
/// add and delete buttons, the four field labels and the restore-preset prompt.
pub const DIALOG_LABELS: [&str; 18] = [
    "view.feed.columns.manage",
    "view.feed.columns.add",
    "common.actions.delete",
    "view.feed.columns.title",
    "view.feed.columns.scope",
    "view.feed.columns.exclude_favorites",
    "view.feed.columns.favorite_groups",
    "view.feed.columns.excluded_favorite_groups",
    "view.feed.columns.types",
    "view.feed.columns.new_column",
    "view.feed.columns.restore_preset",
    "view.feed.columns.restore_preset_title",
    "view.feed.columns.restore_preset_description",
    "view.feed.columns.restore_preset_confirm",
    "view.feed.columns.density_options.compact",
    "view.feed.columns.density_options.dense",
    "common.actions.cancel",
    "common.actions.save",
];

/// The scope a stored `{ kind: 'all', excludedFavoriteGroupKeys }` scope reads as
/// when the exclusion picker opens, i.e. which of the three options is shown.
#[must_use]
pub fn exclusion_for_value(value: &str, previous: &FriendScope) -> FriendScope {
    let excluded = match value {
        "exclude-all" => Some(GroupSelection::All),
        "exclude-selected" => Some(GroupSelection::Groups(
            match &previous.excluded_favorite_group_keys {
                Some(GroupSelection::Groups(keys)) if !keys.is_empty() => keys.clone(),
                _ => vec!["local:".to_owned()],
            },
        )),
        // `exclude-none`, and anything unknown, clears the exclusion.
        _ => None,
    };
    with_excluded(previous, excluded)
}

/// `buildFeedColumnScope`: the scope the picked value stands for, with the
/// previous exclusion kept.
#[must_use]
pub fn scope_for_value(value: &str, previous: &FriendScope, selected: &[String]) -> FriendScope {
    let scope = match value {
        "favorites-all" => FriendScope {
            kind: "favorites".to_owned(),
            group_keys: Some(GroupSelection::All),
            excluded_favorite_group_keys: None,
        },
        "favorites-selected" => FriendScope {
            kind: "favorites".to_owned(),
            group_keys: Some(GroupSelection::Groups(selected.to_vec())),
            excluded_favorite_group_keys: None,
        },
        // `all` and anything unknown fall back to the plain scope, which
        // `{ kind: 'all' }` spells with no group list at all.
        _ => FriendScope {
            kind: "all".to_owned(),
            group_keys: None,
            excluded_favorite_group_keys: None,
        },
    };
    copy_exclusion(previous, scope)
}

/// `updateSelectedColumn({title})`: the title is stored as typed, but a blank
/// title keeps the previous one, as an unnamed column would be dropped on save.
#[must_use]
pub fn with_title(column: &Column, title: &str) -> Column {
    let mut next = column.clone();
    if !title.trim().is_empty() {
        next.title = title.to_owned();
    }
    next
}


/// The manager's draft state: the columns being edited and which one is
/// selected. The dialog keeps its own copy and only commits on close, so a
/// cancelled edit leaves the stored layout untouched.
#[derive(Debug, Clone, PartialEq)]
pub struct ManagerDraft {
    pub columns: Vec<Column>,
    pub selected_id: String,
    /// `restorePresetPromptOpen`: the last column was deleted.
    pub restore_prompt: bool,
}

impl ManagerDraft {
    /// `useState(columns)` / `useState(selectedColumnId)` when the dialog opens;
    /// the selection falls back to the first column.
    #[must_use]
    pub fn open(columns: &[Column], selected_id: &str) -> Self {
        let first = columns.first().map(|column| column.id.clone()).unwrap_or_default();
        Self {
            columns: columns.to_vec(),
            selected_id: if selected_id.is_empty() {
                first
            } else {
                selected_id.to_owned()
            },
            restore_prompt: false,
        }
    }

    /// `selectedColumn`: the selected column, or the first one when the stored
    /// id names nothing.
    #[must_use]
    pub fn selected(&self) -> Option<&Column> {
        self.columns
            .iter()
            .find(|column| column.id == self.selected_id)
            .or_else(|| self.columns.first())
    }

    /// `updateSelectedColumn`: the patch, applied in place.
    pub fn update_selected(&mut self, mut patch: impl FnMut(&mut Column)) {
        let Some(id) = self.selected().map(|column| column.id.clone()) else {
            return;
        };
        for column in &mut self.columns {
            if column.id == id {
                patch(column);
            }
        }
    }

    /// `addColumn`: a new column joins the end and becomes the selection, and
    /// nothing happens at the cap.
    pub fn add(&mut self, mut column: Column) {
        if self.columns.len() >= MAX_COLUMNS {
            return;
        }
        if column.title.is_empty() {
            column.title = "view.feed.columns.new_column".to_owned();
        }
        self.selected_id = column.id.clone();
        self.columns.push(column);
    }

    /// `deleteColumn`: the last column opens the restore-preset prompt instead
    /// of being removed; deleting the selection selects the new first column.
    pub fn delete(&mut self, column_id: &str) {
        if self.columns.len() <= 1 {
            self.restore_prompt = true;
            return;
        }
        self.columns.retain(|column| column.id != column_id);
        if self.selected_id == column_id {
            self.selected_id = self
                .columns
                .first()
                .map(|column| column.id.clone())
                .unwrap_or_default();
        }
    }

    /// `restorePresetColumns`: the presets replace the draft.
    pub fn restore_presets(&mut self) {
        self.columns = default_config();
        self.selected_id = self
            .columns
            .first()
            .map(|column| column.id.clone())
            .unwrap_or_default();
    }

    /// `commitDraftColumns`: the columns to store and the selection to keep. A
    /// selection that no longer names a column falls back to the first.
    #[must_use]
    pub fn commit(&self) -> (Vec<Column>, String) {
        let selected = if self.columns.iter().any(|column| column.id == self.selected_id) {
            self.selected_id.clone()
        } else {
            self.columns
                .first()
                .map(|column| column.id.clone())
                .unwrap_or_default()
        };
        (self.columns.clone(), selected)
    }
}

/// `selectedGroupKeys`: the picked groups, empty unless the column is scoped to
/// favourites by key.
#[must_use]
pub fn selected_group_keys(column: &Column) -> Vec<String> {
    match (&column.config.friend_scope.kind[..], &column.config.friend_scope.group_keys) {
        ("favorites", Some(GroupSelection::Groups(keys))) => keys.clone(),
        _ => Vec::new(),
    }
}

/// `selectedExcludedGroupKeys`: the excluded keys, empty unless the exclusion
/// names them.
#[must_use]
pub fn selected_excluded_group_keys(column: &Column) -> Vec<String> {
    match &column.config.friend_scope.excluded_favorite_group_keys {
        Some(GroupSelection::Groups(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}
