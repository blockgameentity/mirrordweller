//! The page sizes tables offer, and how many entries they keep.

use rune::{El, TextEdit, Tx, row};
use rune_kit::{Kit, TextInput};

use super::{Open, dialog};
use crate::features::settings::{rows, save};
use crate::i18n;
use crate::settingsvalues::{
    build_table_page_size_options, normalize_table_page_sizes, parse_integer_input,
};
use crate::state::State;
use crate::ui;

const MAX_ENTRIES: (i64, i64, i64) = (100, 10_000, 500);
const SEARCH_LIMIT: (i64, i64, i64) = (10_000, 100_000, 50_000);

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub sizes: Vec<i64>,
    pub custom: TextEdit,
    pub max_entries: TextEdit,
    pub search_limit: TextEdit,
}

/// The stored page sizes, sorted, or the defaults.
#[must_use]
pub fn page_sizes_of(s: &State) -> Vec<u32> {
    let stored: Option<Vec<i64>> = s
        .features
        .settings
        .prefs
        .raw("VRCX_tablePageSizes")
        .and_then(|value| serde_json::from_str::<Vec<serde_json::Value>>(value).ok())
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()))
                .collect()
        });
    normalize_table_page_sizes(stored.as_deref())
}

pub fn open_page_sizes(s: &mut State) {
    let sizes = page_sizes_of(s).into_iter().map(i64::from).collect();
    let data = &mut s.features.settings.custom.tables;
    data.sizes = sizes;
    data.custom = TextEdit::new(String::new());
    s.features.settings.custom.open = Open::PageSizes;
}

pub fn open_limits(s: &mut State) {
    let prefs = &s.features.settings.prefs;
    let max = prefs.int("maxTableSize_v2");
    let search = prefs.int("searchLimit");
    let data = &mut s.features.settings.custom.tables;
    data.max_entries = TextEdit::new(max.to_string());
    data.search_limit = TextEdit::new(search.to_string());
}

/// Writes the list and moves the chosen size onto the nearest one still there.
fn save_sizes(s: &mut State) {
    let sizes = normalize_table_page_sizes(Some(&s.features.settings.custom.tables.sizes));
    let current = s.features.settings.prefs.int("VRCX_tablePageSize");
    let nearest = sizes
        .iter()
        .map(|size| i64::from(*size))
        .min_by_key(|size| (size - current).abs())
        .unwrap_or(current);
    let json = serde_json::to_string(&sizes).unwrap_or_else(|_| "[]".to_owned());
    let mut entries = vec![("VRCX_tablePageSizes".to_owned(), json)];
    if nearest != current {
        entries.push(("VRCX_tablePageSize".to_owned(), nearest.to_string()));
    }
    save::save_many(s, entries);
}

fn toggle_size(s: &mut State, size: i64) {
    let sizes = &mut s.features.settings.custom.tables.sizes;
    match sizes.iter().position(|known| *known == size) {
        Some(at) => {
            sizes.remove(at);
        }
        None => sizes.push(size),
    }
    save_sizes(s);
}

fn add_custom(s: &mut State, _tx: &mut Tx) {
    let typed = parse_integer_input(&s.features.settings.custom.tables.custom.text, 0);
    if !(1..=1000).contains(&typed) {
        s.ui.toasts.error(i18n::t("ui.settings.page_size_range", "Page sizes go from 1 to 1000."));
        return;
    }
    let data = &mut s.features.settings.custom.tables;
    data.custom = TextEdit::new(String::new());
    if !data.sizes.contains(&typed) {
        toggle_size(s, typed);
    }
}

/// "OK" also takes a size that was typed and not yet entered.
fn close_page_sizes(s: &mut State, tx: &mut Tx) {
    if !s.features.settings.custom.tables.custom.text.trim().is_empty() {
        add_custom(s, tx);
        // A size out of range stays in the field.
        if !s.features.settings.custom.tables.custom.text.trim().is_empty() {
            return;
        }
        s.ui.toasts.success(i18n::display("common.settings_saved"));
    }
    s.features.settings.custom.open = Open::None;
}

pub fn page_sizes(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.tables;
    let options = build_table_page_size_options(&data.sizes);
    let chips = row().gap(4.0).flex_wrap().children(options.into_iter().map(|size| {
        let size = i64::from(size);
        let on = data.sizes.contains(&size);
        ui::chip(k, &format!("size:{size}"), &size.to_string(), on, move |s, _tx| {
            toggle_size(s, size);
        })
    }));
    let label = i18n::t("ui.settings.page_size_add", "Another size");
    let custom = TextInput::new(&data.custom)
        .label(label.clone())
        .placeholder(label)
        .on_edit(|s: &mut State| &mut s.features.settings.custom.tables.custom)
        .on_submit(add_custom)
        .build(k)
        .key("page-size-add");
    let title = i18n::display("view.settings.appearance.appearance.table_page_sizes");
    let ok = rows::button(k, "page-sizes-ok", &i18n::display("dialog.alertdialog.ok"), close_page_sizes);
    let footer = row().w_full().child(rune::spacer()).child(ok);
    dialog(k, layer, "settings-page-sizes", title, 460.0, vec![chips, custom, footer]);
}

fn within(text: &str, (min, max, _): (i64, i64, i64)) -> Option<i64> {
    text.trim().parse().ok().filter(|value| (min..=max).contains(value))
}

fn save_limits(s: &mut State, _tx: &mut Tx) {
    let data = &s.features.settings.custom.tables;
    let max = within(&data.max_entries.text, MAX_ENTRIES);
    let search = within(&data.search_limit.text, SEARCH_LIMIT);
    let (Some(max), Some(search)) = (max, search) else { return };
    save::save_many(
        s,
        vec![
            ("maxTableSize_v2".to_owned(), max.to_string()),
            ("searchLimit".to_owned(), search.to_string()),
        ],
    );
    s.features.settings.custom.open = Open::None;
    s.ui.toasts.success(i18n::display("common.settings_saved"));
}

pub fn limits(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.tables;
    let mut body = vec![rows::note(k, &i18n::display("prompt.table_entries_settings.description"))];
    let fields = [
        (
            &data.max_entries,
            MAX_ENTRIES,
            "prompt.table_entries_settings.table_max_entries",
            "prompt.table_entries_settings.table_max_entries_error",
            false,
        ),
        (
            &data.search_limit,
            SEARCH_LIMIT,
            "prompt.table_entries_settings.search_limit_returns",
            "prompt.table_entries_settings.search_limit_returns_error",
            true,
        ),
    ];
    for (edit, range, label, error, search) in fields {
        let label = i18n::display(label);
        body.push(rows::note(k, &label));
        body.push(
            TextInput::new(edit)
                .label(label)
                .on_edit(move |s: &mut State| {
                    let data = &mut s.features.settings.custom.tables;
                    if search { &mut data.search_limit } else { &mut data.max_entries }
                })
                .on_submit(save_limits)
                .build(k)
                .key(format!("limit:{search}")),
        );
        if within(&edit.text, range).is_none() {
            let message = i18n::display_with(
                error,
                &[("min", &range.0.to_string()), ("max", &range.1.to_string())],
            );
            body.push(rune::text(message).font(k.ty.small).color(k.c.danger.icon));
        }
    }
    body.push(rows::button(k, "limits-save", &i18n::display("common.actions.save"), save_limits));
    let title = i18n::display("prompt.table_entries_settings.header");
    dialog(k, layer, "settings-table-limits", title, 400.0, body);
}
