//! The favorites page, ported from `src/features/favorites/FavoritesPage.tsx`,
//! `FavoritesToolbar.tsx`, `FavoritesPanels.tsx`, `FavoritesGroupRail.tsx` and
//! `FavoritesSelectionBar.tsx`.
//!
//! The sort chain and the density records come from [`crate::favorites`]; this
//! module adds what the page itself owns: the search filter and its mode, the
//! group rail that narrows the list, the card each layout draws, and the
//! selection bar with its bulk actions.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text, text_input};
use rune::TextStyle;

use crate::favorites::{self, DensityConfig, Kind, SortValue};
use crate::state::{FavoriteRow, State};
use crate::theme::Palette;

/// `FavoriteSearchMode`: what the toolbar's search matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMode {
    #[default]
    Name,
    Tag,
}

impl SearchMode {
    /// The mode's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Tag => "tag",
        }
    }

    /// Parses a stored mode, mapping anything unknown to `name`.
    #[must_use]
    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "tag" => Self::Tag,
            _ => Self::Name,
        }
    }
}

/// The toolbar's sort choices for `kind`, in the order it lists them: name,
/// date, custom, and players only for worlds.
#[must_use]
pub fn sort_options(kind: Kind) -> Vec<SortValue> {
    let mut values = vec![SortValue::Name, SortValue::Date, SortValue::Custom];
    if kind == Kind::World {
        values.push(SortValue::Players);
    }
    values
}

/// `title_key` for a sort value, as `FavoritesToolbar` labels them.
#[must_use]
pub fn sort_label(value: SortValue) -> &'static str {
    match value {
        SortValue::Name => "view.search.avatar.sort_name",
        SortValue::Date => "view.favorite.label.sort_by_date",
        SortValue::Players => "view.favorite.label.sort_by_players",
        SortValue::Custom => "view.favorite.label.sort_by_custom",
    }
}

/// Whether a row passes the search: the trimmed, lowercased query, matched
/// against the name or the tags.
#[must_use]
pub fn matches(row: &FavoriteRow, mode: SearchMode, query: &str) -> bool {
    let needle = favorites::normalize_search_value(query);
    if needle.is_empty() {
        return true;
    }
    match mode {
        SearchMode::Name => favorites::normalize_search_value(&row.title).contains(&needle),
        SearchMode::Tag => row
            .tags
            .iter()
            .any(|tag| favorites::normalize_search_value(tag).contains(&needle)),
    }
}

/// The group rail's entries, in the order they first appear.
#[must_use]
pub fn group_rail(rows: &[FavoriteRow]) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for row in rows {
        let group = row.group.trim();
        if group.is_empty() {
            continue;
        }
        if !groups.iter().any(|existing| existing == group) {
            groups.push(group.to_owned());
        }
    }
    groups
}

/// The rows the page draws, in sort order.
#[must_use]
pub fn visible_rows(s: &State, kind: Kind) -> Vec<FavoriteRow> {
    let sort = favorites::normalize_sort_value(kind, Some(&s.favorite_sort));
    let mode = SearchMode::parse(&s.favorite_search_mode);
    let group = s.favorite_group.as_str();
    let items: Vec<favorites::SortableItem> = s
        .favorite_rows
        .iter()
        .filter(|row| row.kind == kind)
        .filter(|row| group == "*" || row.group == group)
        .filter(|row| matches(row, mode, &s.favorite_search))
        .map(|row| favorites::SortableItem {
            id: row.id.clone(),
            title: row.title.clone(),
            order_index: row.order_index,
            custom_index: row.custom_index,
            player_count: row.player_count,
        })
        .collect();
    let sorted = favorites::sort_items(&items, sort);
    sorted
        .into_iter()
        .filter_map(|item| s.favorite_rows.iter().find(|row| row.id == item.id).cloned())
        .collect()
}

/// One card: the media box the density gives it, the title and the detail.
fn card(s: &State, p: &Palette, entry: &FavoriteRow, config: DensityConfig, column_width: f32) -> El {
    let row = entry;
    let selected = s.favorite_selected.iter().any(|id| id == &row.id);
    let height = favorites::card_height(config, column_width, false);
    let mut body = match config {
        DensityConfig::Cover {
            text_area_height,
            image_aspect_ratio,
            ..
        } => {
            let media_height = (column_width / image_aspect_ratio).round();
            col()
                .key(format!("favorite-{}", row.id))
                .role("button")
                .label(row.title.clone())
                .checked(selected)
                .focusable(true)
                .w(column_width)
                .h(height)
                .gap(0.0)
                .radius(radius::MD)
                .fill(p.theme.card)
                .border(1.0, if selected { p.accent } else { p.theme.separator })
                .child(media(p, row, column_width, media_height))
                .child(
                    col()
                        .key(format!("favorite-text-{}", row.id))
                        .w_full()
                        .h(text_area_height)
                        .padding(space::S1)
                        .gap(1.0)
                        .child(title_text(p, row))
                        .child(detail_text(p, row)),
                )
        }
        DensityConfig::Row {
            row_height,
            media_width,
            media_height,
            ..
        } => rune::row()
            .key(format!("favorite-{}", row.id))
            .role("button")
            .label(row.title.clone())
            .checked(selected)
            .focusable(true)
            .w_full()
            .h(row_height)
            .padding(space::S1)
            .gap(space::S2)
            .items_center()
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, if selected { p.accent } else { p.theme.separator })
            .child(media(p, row, media_width, media_height))
            .child(
                col()
                    .grow(1.0)
                    .gap(1.0)
                    .child(title_text(p, row))
                    .child(detail_text(p, row)),
            ),
    };
    let id = row.id.clone();
    body = body.on_press(move |s: &mut State| {
        if let Some(position) = s.favorite_selected.iter().position(|entry| entry == &id) {
            s.favorite_selected.remove(position);
        } else {
            s.favorite_selected.push(id.clone());
        }
    });
    body
}

fn media(p: &Palette, row: &FavoriteRow, width: f32, height: f32) -> El {
    let placeholder = row
        .title
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    el()
        .key(format!("favorite-image-{}", row.id))
        .w(width)
        .h(height)
        .center()
        .radius(radius::SM)
        .fill(p.theme.control_off)
        .child(
            text(placeholder)
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
}

fn title_text(p: &Palette, row: &FavoriteRow) -> El {
    text(row.title.clone())
        .key(format!("favorite-title-{}", row.id))
        .font(type_::BODY)
        .color(p.theme.text)
}
fn detail_text(p: &Palette, row: &FavoriteRow) -> El {
    let detail = if row.unavailable {
        "view.favorite.unavailable".to_owned()
    } else if row.detail.is_empty() {
        row.id.clone()
    } else {
        row.detail.clone()
    };
    text(detail)
        .key(format!("favorite-detail-{}", row.id))
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

/// The toolbar: the sort picker, the density picker, the search box and the
/// page's actions.
fn toolbar(s: &State, p: &Palette, kind: Kind) -> El {
    let sort = favorites::normalize_sort_value(kind, Some(&s.favorite_sort));
    let mut sorts = row().key("favorite-sort-options").gap(space::S1).items_center();
    for value in sort_options(kind) {
        let active = value == sort;
        let key = value.key().to_owned();
        sorts = sorts.child(
            text(value.key().to_owned())
                .key(format!("favorite-sort-{key}"))
                .role("button")
                .label(sort_label(value).to_owned())
                .checked(active)
                .focusable(true)
                .font(type_::LABEL)
                .color(if active { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut State| s.favorite_sort = key.clone()),
        );
    }
    let mode = SearchMode::parse(&s.favorite_search_mode);
    let mut modes = row().key("favorite-search-modes").gap(space::S1).items_center();
    for value in [SearchMode::Name, SearchMode::Tag] {
        let active = value == mode;
        let key = value.key().to_owned();
        modes = modes.child(
            text(value.key().to_owned())
                .key(format!("favorite-search-mode-{}", value.key()))
                .role("button")
                .label(value.key().to_owned())
                .checked(active)
                .focusable(true)
                .font(type_::MONO_CAPTION)
                .color(if active { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut State| s.favorite_search_mode = key.clone()),
        );
    }
    let current = favorites::sanitize_density(kind, Some(&s.favorite_density));
    let mut densities = row().key("favorite-density-options").gap(space::S1).items_center();
    for (value, label_key) in favorites::DENSITY_OPTIONS {
        let active = value == current.key();
        let value = value.to_owned();
        densities = densities.child(
            text(value.clone())
                .key(format!("favorite-density-{value}"))
                .role("button")
                .label(label_key.to_owned())
                .checked(active)
                .focusable(true)
                .font(type_::LABEL)
                .color(if active { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut State| s.favorite_density = value.clone()),
        );
    }
    col()
        .key("favorites-toolbar")
        .w_full()
        .gap(space::S1)
        .child(
            row()
                .w_full()
                .gap(space::S2)
                .items_center()
                .child(sorts)
                .child(densities),
        )
        .child(
            row()
                .w_full()
                .gap(space::S2)
                .items_center()
                .child(
                    text_input(&s.favorite_search_input, TextStyle::new(13.0, 400.0))
                        .key("favorite-search")
                        .single_line()
                        .grow(1.0)
                        .padding(space::S1)
                        .radius(radius::SM)
                        .fill(p.theme.card)
                        .color(p.theme.text)
                        .placeholder("Search favorites".to_owned(), p.theme.text_secondary)
                        .on_input_change(|s: &mut State, _tx: &mut rune::Tx| {
                            s.favorite_search = s.favorite_search_input.text.trim().to_lowercase();
                        })
                        .on_edit(|s: &mut State| &mut s.favorite_search_input),
                )
                .child(modes)
                .child(action(p, "favorite-import", "view.favorite.import"))
                .child(action(p, "favorite-export", "view.favorite.export")),
        )
}

#[path = "favoritespage_part.rs"]
mod part;
pub use part::*;
