//! Search across every setting, and the jump to one.

use rune::{El, TextEdit, Tx, col, row, text};
use rune_kit::Kit;

use super::page::{context, open_tab, shown};
use crate::i18n;
use crate::settingsmanifest::{self, Entry};
use crate::settingssearch::{Document, search_index};
use crate::state::State;
use crate::ui;
use crate::ui::icons;

fn documents(s: &State) -> Vec<(Document, Entry)> {
    let context = context(s);
    settingsmanifest::TABS
        .iter()
        .flat_map(|(tab, _)| settingsmanifest::visible_entries(tab, context))
        .filter(|entry| shown(s, entry))
        .map(|entry| {
            let label = i18n::display(entry.label_key);
            let detail = entry.description_key.map(i18n::display).unwrap_or_default();
            let card = settingsmanifest::card(entry.card_id)
                .map(|card| i18n::display(card.title_key))
                .unwrap_or_default();
            let tab = settingsmanifest::tab_label_key(entry.tab)
                .map(i18n::display)
                .unwrap_or_default();
            let document = Document::new(entry.id, &[&label], &[&detail], &[&card, &tab]);
            (document, entry)
        })
        .collect()
}

#[must_use]
pub fn results(s: &State, k: &Kit, query: &str) -> El {
    let (index, entries): (Vec<Document>, Vec<Entry>) = documents(s).into_iter().unzip();
    let found = search_index(&index, query, 40);
    if found.is_empty() {
        return ui::empty(
            k,
            &icons::SEARCH,
            &i18n::t("ui.settings.no_match", "No setting matches"),
            &i18n::t("ui.settings.no_match_detail", "Try a shorter word."),
            None,
        );
    }
    col().w_full().children(found.into_iter().filter_map(|document| {
        let position = index.iter().position(|other| std::ptr::eq(other, document))?;
        let entry = *entries.get(position)?;
        let label = settingsmanifest::full_label(&entry);
        let place = [
            settingsmanifest::tab_label_key(entry.tab).map(i18n::display),
            settingsmanifest::card(entry.card_id).map(|card| i18n::display(card.title_key)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        Some(
            row()
                .key(format!("result:{}", entry.id))
                .role("button")
                .label(label.clone())
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(12.0)
                .items_center()
                .radius(8.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| jump(s, entry.id, tx))
                .child(text(label).font(k.ty.ui).color(k.c.text_base).grow(1.0))
                .child(text(place).font(k.ty.small).color(k.c.text_faint)),
        )
    }))
}

/// Opens the category holding `id`, scrolls to the row and marks it.
pub fn jump(s: &mut State, id: &'static str, tx: &mut Tx) {
    let Some(entry) = settingsmanifest::entry(id) else { return };
    let tab = entry.tab;
    open_tab(s, tab, tx);
    s.features.settings.search = TextEdit::new(String::new());
    s.features.settings.highlight = Some(id.to_owned());
    tx.scroll_into_view(id);
}
