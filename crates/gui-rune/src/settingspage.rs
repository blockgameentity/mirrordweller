//! The settings page, driven by the ported manifest
//! (`src/shared/constants/settingsManifest.ts`) instead of a hand-written list.
//!
//! The ten tabs are the manifest's, each tab lists its cards in declaration
//! order, and each card lists the rows this host shows: a platform gate or a
//! runtime requirement removes a row exactly as the web page does. The layout
//! mirrors `SettingsPage.tsx`: the title and subtitle beside the search field,
//! a 176px vertical tab rail on the left and the cards in a scrolling column.

use std::collections::BTreeMap;

use rune::tok::{radius, space, type_};
use rune::{El, ScrollSpec, col, el, row, text, text_input};
use rune::TextStyle;

use crate::settingsmanifest::{self, Context, Entry};
use crate::theme::Palette;

#[path = "settingspage_rows.rs"]
mod rows_part;
pub(crate) use rows_part::{card_block, entry_row};

/// The settings values, keyed by `prefKey`. A row without a key has no switch.
pub type Toggles = BTreeMap<String, bool>;

/// Whether a row matches the page's search: its id, its label key or its
/// description key, lowercased and trimmed.
#[must_use]
pub fn matches_query(entry: &Entry, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    entry.id.to_lowercase().contains(&needle)
        || entry.label_key.to_lowercase().contains(&needle)
        || entry
            .description_key
            .is_some_and(|key| key.to_lowercase().contains(&needle))
}

/// The rows of one tab this host shows, filtered by `query`.
#[must_use]
pub fn rows_of(tab: &str, context: Context, query: &str) -> Vec<Entry> {
    settingsmanifest::visible_entries(tab, context)
        .into_iter()
        .filter(|entry| matches_query(entry, query))
        .collect()
}

/// The tab the page shows: the stored one when it is a real tab, else `system`.
#[must_use]
pub fn active_tab(stored: &str) -> &'static str {
    settingsmanifest::tab_label_key(stored)
        .map(|_| {
            settingsmanifest::TABS
                .iter()
                .find(|(value, _)| *value == stored)
                .map_or("system", |(value, _)| *value)
        })
        .unwrap_or("system")
}

/// The text a row shows for its translation key: the last segment, underscores
/// turned into spaces, capitalised. The full key stays the a11y label.
#[must_use]
pub fn short_label(key: &str) -> String {
    crate::i18n::display(key)
}

/// The value a switch shows: the stored toggle, or the row's default (`false`).
#[must_use]
pub fn toggle_value(toggles: &Toggles, entry: &Entry) -> bool {
    entry
        .pref_key
        .and_then(|key| toggles.get(key).copied())
        .unwrap_or(false)
}

/// `SETTINGS_TAB_ICONS`: the glyph each tab shows. The shell draws no SVG, so
/// the glyph stands in for the Lucide icon and keeps it distinct per tab.
#[must_use]
pub fn tab_icon(tab: &str) -> &'static str {
    match tab {
        "system" => "M",
        "interface" => "P",
        "social" => "U",
        "ai" => "B",
        "notifications" => "N",
        "vr" => "G",
        "media" => "I",
        "integrations" => "X",
        "advanced" => "T",
        "feedback" => "S",
        _ => "C",
    }
}

/// The page header: title and subtitle on the left, the search field on the
/// right, exactly as `PageScaffold` and `ToolbarSearch` place them.
fn header(s: &crate::State, p: &Palette) -> El {
    row()
        .key("settings-header")
        .w_full()
        .items_center()
        .justify_between()
        .gap(16.0)
        .child(
            col()
                .key("settings-heading")
                .gap(2.0)
                .child(
                    text(crate::i18n::display("view.settings.header"))
                        .key("settings-title")
                        .font(type_::TITLE)
                        .color(p.theme.text),
                )
                .child(
                    text(crate::i18n::display("view.settings.subtitle"))
                        .key("settings-subtitle")
                        .font(type_::LABEL)
                        .color(p.theme.text_secondary),
                ),
        )
        .child(
            text_input(&s.settings_query, TextStyle::new(13.0, 400.0))
                .key("settings-search")
                .label(crate::i18n::display("view.settings.search.placeholder"))
                .single_line()
                .w(240.0)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .placeholder(crate::i18n::display("view.settings.search.placeholder"),
                    p.theme.text_secondary,
                )
                .on_edit(|s: &mut crate::State| &mut s.settings_query),
        )
}

/// The vertical tab rail: one trigger per manifest tab, the active one marked,
/// as `TabsList` lays it out at `w-44`.
fn tab_rail(s: &crate::State, p: &Palette) -> El {
    let mut rail = col().key("settings-tabs").w(176.0).gap(2.0);
    for (value, key) in settingsmanifest::TABS {
        let active = s.settings_tab == value;
        rail = rail.child(
            row()
                .key(format!("settings-tab-{value}"))
                .role("tab")
                .label((*key).to_owned())
                .checked(active)
                .focusable(true)
                .w_full()
                .h(30.0)
                .px(space::S3)
                .items_center()
                .gap(space::S2)
                .radius(radius::SM)
                .fill(if active { p.theme.hover } else { p.theme.card })
                .on_press(move |s: &mut crate::State| s.settings_tab = (*value).to_owned())
                .child(
                    text(tab_icon(value).to_owned())
                        .key(format!("settings-tab-icon-{value}"))
                        .font(type_::MONO_CAPTION)
                        .color(if active { p.accent } else { p.theme.text_secondary }),
                )
                .child(
                    text(short_label(key))
                        .key(format!("settings-tab-label-{value}"))
                        .font(type_::LABEL)
                        .color(if active { p.accent } else { p.theme.text_secondary }),
                ),
        );
    }
    rail
}

/// The card column: any extra rows the shell owns, then every card of the
/// active tab in declaration order, filtered by the search box.
fn body(s: &crate::State, p: &Palette, extras: Vec<El>) -> El {
    let context = Context::default();
    let tab = active_tab(&s.settings_tab);
    let rows = rows_of(tab, context, &s.settings_query.text);
    let mut content = col().key("settings-content").w_full().gap(16.0);
    for extra in extras {
        content = content.child(extra);
    }
    if rows.is_empty() {
        return content.child(
            text(crate::i18n::display("view.settings.search.no_results"))
                .key("settings-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    let mut current: &str = "";
    let mut pending: Vec<El> = Vec::new();
    for entry in &rows {
        if entry.card_id != current {
            if !pending.is_empty() {
                content = content.child(card_block(p, current, std::mem::take(&mut pending)));
            }
            current = entry.card_id;
        }
        pending.push(entry_row(s, p, entry));
    }
    if !pending.is_empty() {
        content = content.child(card_block(p, current, pending));
    }
    content
}

/// The whole page: the header, then the tab rail beside the scrolling cards.
///
/// `extras` are the rows the shell owns beyond the manifest — the renderer
/// switch, the status bar toggles — drawn at the top of the card column.
#[must_use]
pub fn page(s: &crate::State, p: &Palette, extras: Vec<El>) -> Vec<El> {
    vec![
        header(s, p),
        row()
            .key("settings-body")
            .w_full()
            .h_full()
            .min_h(0.0)
            .grow(1.0)
            .gap(16.0)
            .child(tab_rail(s, p))
            .child(
                el()
                    .key("settings-scroll")
                    .h_full()
                    .min_h(0.0)
                    .w(820.0)
                    .scroll(ScrollSpec::default())
                    .child(body(s, p, extras)),
            ),
    ]
}

#[cfg(test)]
#[path = "settingspage_tests.rs"]

mod tests;
