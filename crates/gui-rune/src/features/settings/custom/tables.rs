//! How many entries tables keep.

use rune::{El, TextEdit, Tx};
use rune_kit::{Kit, TextInput};

use super::{Open, dialog};
use crate::features::settings::{rows, save};
use crate::i18n;
use crate::state::State;

const MAX_ENTRIES: (i64, i64, i64) = (100, 10_000, 500);
const SEARCH_LIMIT: (i64, i64, i64) = (10_000, 100_000, 50_000);

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub max_entries: TextEdit,
    pub search_limit: TextEdit,
}

pub fn open_limits(s: &mut State) {
    let prefs = &s.features.settings.prefs;
    let max = prefs.int("maxTableSize_v2");
    let search = prefs.int("searchLimit");
    let data = &mut s.features.settings.custom.tables;
    data.max_entries = TextEdit::new(max.to_string());
    data.search_limit = TextEdit::new(search.to_string());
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
                .width(None)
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
    let save = rows::primary(k, "limits-save", &i18n::display("common.actions.save"), save_limits);
    body.push(rune::row().w_full().justify_end().child(save));
    let title = i18n::display("prompt.table_entries_settings.header");
    dialog(k, layer, "settings-table-limits", title, 400.0, body);
}
