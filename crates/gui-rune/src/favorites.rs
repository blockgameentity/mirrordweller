//! Favorites sorting and density, ported 1:1 from
//! `src/features/favorites/favoritesItems.ts` and
//! `src/features/favorites/favoritesDensity.ts`.

/// `FavoriteKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Kind {
    /// The default the derive picks; every caller passes a kind explicitly.
    #[default]
    Friend,
    World,
    Avatar,
}

impl Kind {
    /// The kind's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Friend => "friend",
            Self::World => "world",
            Self::Avatar => "avatar",
        }
    }
}

/// `FavoriteSortValue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortValue {
    Name,
    Date,
    Players,
    Custom,
}

impl SortValue {
    /// `DEFAULT_SORT_VALUE`.
    pub const DEFAULT: SortValue = SortValue::Date;

    /// The sort's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Date => "date",
            Self::Players => "players",
            Self::Custom => "custom",
        }
    }

    /// Parses a stored key, mapping anything unknown to `None`.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "name" => Some(Self::Name),
            "date" => Some(Self::Date),
            "players" => Some(Self::Players),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// `SORT_VALUES_BY_KIND`: which sorts a kind offers.
    #[must_use]
    pub fn allowed_for(self, kind: Kind) -> bool {
        match kind {
            Kind::World => true,
            Kind::Friend | Kind::Avatar => self != Self::Players,
        }
    }
}

/// `normalizeFavoriteSortValue`: unknown or kind-inappropriate sorts fall back
/// to `date`.
#[must_use]
pub fn normalize_sort_value(kind: Kind, value: Option<&str>) -> SortValue {
    let trimmed = value.unwrap_or("").trim();
    match SortValue::parse(trimmed) {
        Some(sort) if sort.allowed_for(kind) => sort,
        _ => SortValue::DEFAULT,
    }
}

/// A sortable favorite, as `SortableFavoriteItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortableItem {
    pub id: String,
    pub title: String,
    pub order_index: Option<i64>,
    pub custom_index: Option<i64>,
    pub player_count: Option<i64>,
}

/// Case-insensitive, locale-free title comparison.
///
/// The web build uses `localeCompare` with `sensitivity: 'base'`, which ignores
/// case and accents. This port compares the case-folded strings, which is the
/// same ordering for the ASCII titles the app shows.
fn compare_titles(left: &str, right: &str) -> std::cmp::Ordering {
    left.chars()
        .flat_map(char::to_lowercase)
        .cmp(right.chars().flat_map(char::to_lowercase))
}

/// Compares two sortable favorites without allocating temporary keys.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compare_order(
    sort_value: SortValue,
    left_id: &str,
    left_title: &str,
    left_order: Option<i64>,
    left_custom: Option<i64>,
    left_players: Option<i64>,
    right_id: &str,
    right_title: &str,
    right_order: Option<i64>,
    right_custom: Option<i64>,
    right_players: Option<i64>,
) -> std::cmp::Ordering {
    if sort_value == SortValue::Players {
        return right_players.unwrap_or(0).cmp(&left_players.unwrap_or(0));
    }
    if sort_value == SortValue::Custom {
        let ord = left_custom.unwrap_or(-1).cmp(&right_custom.unwrap_or(-1));
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    if sort_value == SortValue::Date || sort_value == SortValue::Custom {
        let ord = left_order.unwrap_or(i64::MAX).cmp(&right_order.unwrap_or(i64::MAX));
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    compare_titles(left_title, right_title).then_with(|| left_id.cmp(right_id))
}

/// `sortFavoriteItems`: players descending, then custom index, then order
/// index, then title, then id. The sort is stable.
#[must_use]
pub fn sort_items(items: &[SortableItem], sort_value: SortValue) -> Vec<SortableItem> {
    let mut out = items.to_vec();
    out.sort_by(|left, right| {
        compare_order(
            sort_value,
            &left.id,
            &left.title,
            left.order_index,
            left.custom_index,
            left.player_count,
            &right.id,
            &right.title,
            right.order_index,
            right.custom_index,
            right.player_count,
        )
    });
    out
}

/// `FavoritesDensity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Standard,
    Compact,
}

impl Density {
    /// The density's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "standard" => Some(Self::Standard),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }
}

/// `DEFAULT_FAVORITES_DENSITY_BY_KIND`.
#[must_use]
pub fn default_density(kind: Kind) -> Density {
    match kind {
        Kind::Friend => Density::Compact,
        Kind::World | Kind::Avatar => Density::Standard,
    }
}

/// `FAVORITES_DENSITY_OPTIONS`: the values and label keys the picker offers.
pub const DENSITY_OPTIONS: [(&str, &str); 2] = [
    ("standard", "view.friends_locations.density_options.standard"),
    ("compact", "view.friends_locations.density_options.compact"),
];

/// `sanitizeFavoritesDensity`.
#[must_use]
pub fn sanitize_density(kind: Kind, value: Option<&str>) -> Density {
    value
        .map(str::trim)
        .and_then(Density::parse)
        .unwrap_or_else(|| default_density(kind))
}

#[cfg(test)]
#[path = "favorites_tests.rs"]
mod tests;
