//! The feed's column layout, ported 1:1 from
//! `src/features/feed/feedColumnsState.ts` and `feedColumnsDensity.ts`.
//!
//! A column is a saved view: a width, a friend scope and the feed types it
//! shows. [`crate::feedtime`] owns the scope itself; this module owns the
//! presets, the sanitisers and the density presets.

use crate::feedtime::{ColumnConfig, FriendScope, GroupSelection};

/// `MAX_FEED_COLUMNS`.
pub const MAX_COLUMNS: usize = 8;
/// `MIN_COLUMN_WIDTH`.
pub const MIN_COLUMN_WIDTH: u32 = 280;
/// `MAX_COLUMN_WIDTH`.
pub const MAX_COLUMN_WIDTH: u32 = 420;
/// `DEFAULT_COLUMN_WIDTH`.
pub const DEFAULT_COLUMN_WIDTH: u32 = 320;

/// `FEED_FILTER_TYPES`, in declaration order.
pub const ALL_FEED_TYPES: [&str; 6] = ["GPS", "Online", "Offline", "Status", "Avatar", "Bio"];

/// A feed column's config: the scope and types [`crate::feedtime`] reads, plus
/// the title and width the pane draws it with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub id: String,
    pub title: String,
    pub width: u32,
    pub config: ColumnConfig,
}

/// `FEED_COLUMNS_DEFAULT_CONFIG`, in declaration order.
#[must_use]
pub fn default_config() -> Vec<Column> {
    let all = || ALL_FEED_TYPES.iter().map(|value| (*value).to_owned()).collect();
    let favorites = FriendScope {
        kind: "favorites".to_owned(),
        group_keys: Some(GroupSelection::All),
        excluded_favorite_group_keys: None,
    };
    let excluding = FriendScope {
        kind: "all".to_owned(),
        group_keys: Some(GroupSelection::All),
        excluded_favorite_group_keys: Some(GroupSelection::All),
    };
    vec![
        Column {
            id: "fav".to_owned(),
            title: "Favorites".to_owned(),
            width: DEFAULT_COLUMN_WIDTH,
            config: ColumnConfig {
                friend_scope: favorites,
                feed_types: all(),
            },
        },
        Column {
            id: "location".to_owned(),
            title: "Location".to_owned(),
            width: DEFAULT_COLUMN_WIDTH,
            config: ColumnConfig {
                friend_scope: excluding.clone(),
                feed_types: vec!["GPS".to_owned()],
            },
        },
        Column {
            id: "profile".to_owned(),
            title: "Profile".to_owned(),
            width: DEFAULT_COLUMN_WIDTH,
            config: ColumnConfig {
                friend_scope: excluding.clone(),
                feed_types: vec!["Status".to_owned(), "Avatar".to_owned(), "Bio".to_owned()],
            },
        },
        Column {
            id: "presence".to_owned(),
            title: "Presence".to_owned(),
            width: DEFAULT_COLUMN_WIDTH,
            config: ColumnConfig {
                friend_scope: excluding,
                feed_types: vec!["Online".to_owned(), "Offline".to_owned()],
            },
        },
    ]
}

/// `sanitizeWidth`: `parseInt` then clamp, with the default when the text is not
/// a number at all.
#[must_use]
pub fn sanitize_width(value: Option<&str>) -> u32 {
    let Some(value) = value else {
        return DEFAULT_COLUMN_WIDTH;
    };
    match value.trim().parse::<i64>() {
        Ok(number) => number.clamp(i64::from(MIN_COLUMN_WIDTH), i64::from(MAX_COLUMN_WIDTH)) as u32,
        Err(_) => DEFAULT_COLUMN_WIDTH,
    }
}

/// `sanitizeFeedTypes`: only the known types, each once, in the order given.
#[must_use]
pub fn sanitize_feed_types(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        if ALL_FEED_TYPES.contains(&value.as_str()) && !out.contains(value) {
            out.push(value.clone());
        }
    }
    out
}

/// `sanitizeFeedViewMode`.
#[must_use]
pub fn sanitize_view_mode(value: Option<&str>) -> &'static str {
    match value {
        Some("columns") => "columns",
        _ => "table",
    }
}

/// `sanitizeFeedColumnConfig`: a column needs a title and at least one known
/// type; without them it is dropped, which is why a saved list can shrink.
#[must_use]
pub fn sanitize_column(
    id: Option<&str>,
    title: Option<&str>,
    width: Option<&str>,
    feed_types: &[String],
    friend_scope: FriendScope,
) -> Option<Column> {
    let feed_types = sanitize_feed_types(feed_types);
    if feed_types.is_empty() {
        return None;
    }
    let title = title.map(str::trim).filter(|title| !title.is_empty())?;
    let id = id.map(str::trim).filter(|id| !id.is_empty()).unwrap_or("fav");
    Some(Column {
        id: id.to_owned(),
        // The `Fav` title of an early release is renamed on load.
        title: if id == "fav" && title == "Fav" {
            "Favorites".to_owned()
        } else {
            title.to_owned()
        },
        width: sanitize_width(width),
        config: ColumnConfig {
            friend_scope,
            feed_types,
        },
    })
}

/// `MAX_FEED_COLUMNS`: a saved layout keeps its first eight columns.
#[must_use]
pub fn clamp_columns(mut columns: Vec<Column>) -> Vec<Column> {
    columns.truncate(MAX_COLUMNS);
    columns
}

/// `createFeedColumnConfig`: a new column with the patch applied, its types
/// defaulting to every type when the patch names none.
#[must_use]
pub fn create_column(
    id: Option<&str>,
    title: Option<&str>,
    width: Option<&str>,
    feed_types: &[String],
    friend_scope: FriendScope,
    fallback_id: &str,
) -> Column {
    let types = sanitize_feed_types(feed_types);
    Column {
        id: id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .unwrap_or(fallback_id)
            .to_owned(),
        title: title
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or("New Column")
            .to_owned(),
        width: sanitize_width(width),
        config: ColumnConfig {
            friend_scope,
            feed_types: if types.is_empty() {
                ALL_FEED_TYPES.iter().map(|value| (*value).to_owned()).collect()
            } else {
                types
            },
        },
    }
}

/// `toggleValue`: the value joins the list, or leaves it when it was there.
#[must_use]
pub fn toggle_value<T: PartialEq + Clone>(values: &[T], value: &T) -> Vec<T> {
    if values.contains(value) {
        values.iter().filter(|entry| *entry != value).cloned().collect()
    } else {
        let mut next = values.to_vec();
        next.push(value.clone());
        next
    }
}

/// `resolveScopeSelectValue`: which scope the manager's picker shows.
#[must_use]
pub fn scope_select_value(scope: &FriendScope) -> &'static str {
    if scope.kind != "favorites" {
        return "all";
    }
    match &scope.group_keys {
        Some(GroupSelection::All) | None => "favorites-all",
        Some(GroupSelection::Groups(_)) => "favorites-selected",
    }
}

/// `resolveExcludedFavoriteGroupSelectValue`: which exclusion the picker shows.
#[must_use]
pub fn excluded_select_value(scope: &FriendScope) -> &'static str {
    match &scope.excluded_favorite_group_keys {
        Some(GroupSelection::All) => "exclude-all",
        Some(GroupSelection::Groups(keys)) if !keys.is_empty() => "exclude-selected",
        _ => "exclude-none",
    }
}

/// `withExcludedFavoriteGroups`: setting or clearing the exclusion.
#[must_use]
pub fn with_excluded(scope: &FriendScope, excluded: Option<GroupSelection>) -> FriendScope {
    let mut next = scope.clone();
    next.excluded_favorite_group_keys = excluded;
    next
}

/// The column density presets, `feedColumnsDensity.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Compact,
    Dense,
}

impl Density {
    /// `sanitizeFeedColumnDensity`.
    #[must_use]
    pub fn sanitize(value: Option<&str>) -> Self {
        match value {
            Some("dense") => Self::Dense,
            _ => Self::Compact,
        }
    }

    /// The configuration `getFeedColumnDensityConfig` returns.
    #[must_use]
    pub fn config(self) -> DensityConfig {
        match self {
            Self::Compact => DensityConfig {
                density: self,
                row_height: 60.0,
                show_avatar: true,
                avatar_size: 32.0,
            },
            Self::Dense => DensityConfig {
                density: self,
                row_height: 48.0,
                show_avatar: false,
                avatar_size: 0.0,
            },
        }
    }
}

/// `FeedColumnDensityConfig`, the numbers a pane lays rows out with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DensityConfig {
    pub density: Density,
    pub row_height: f32,
    pub show_avatar: bool,
    pub avatar_size: f32,
}

/// `FEED_COLUMN_DENSITY_OPTIONS`.
pub const DENSITY_OPTIONS: [(&str, &str); 2] = [
    ("compact", "view.feed.columns.density_options.compact"),
    ("dense", "view.feed.columns.density_options.dense"),
];

#[cfg(test)]
#[path = "feedcolumns_tests.rs"]
mod tests;

#[path = "feedcolumnscope.rs"]
mod scope;
pub use scope::*;
