//! Search across every setting, and the jump to one.

use rune::{El, TextEdit, Tx, col, icon, row, text};
use rune_kit::Kit;

use super::behind::behind;
use super::page::{context, open_tab, possible};
use crate::i18n;
use crate::settingsmanifest;
use crate::settingssearch::{Document, search_index};
use crate::state::State;
use crate::ui;
use crate::ui::icons;

/// A row that search can find, and how it is listed.
struct Found {
    /// The row it leads to: its own, or the one that brings it onto the page.
    id: &'static str,
    label: String,
    /// The category and the heading it stands under.
    place: String,
}

fn documents(s: &State) -> Vec<(Document, Found)> {
    let context = context(s);
    let listed = settingsmanifest::TABS
        .iter()
        .flat_map(|(tab, _)| settingsmanifest::visible_entries(tab, context))
        .filter(|entry| possible(s, entry))
        .map(|entry| {
            let label = i18n::display(entry.label_key);
            let detail = entry.description_key.map(i18n::display).unwrap_or_default();
            let first = behind(s, &entry);
            let place = [
                settingsmanifest::tab_label_key(entry.tab).map(i18n::display),
                settingsmanifest::card(entry.card_id).map(|card| i18n::display(card.title_key)),
                first.and_then(settingsmanifest::entry).map(settingsmanifest::full_label),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let document = Document::new(entry.id, &[&label], &[&detail], &[&place]);
            (document, Found { id: first.unwrap_or(entry.id), label: settingsmanifest::full_label(&entry), place })
        });
    let beyond = super::beyond().into_iter().map(|row| {
        let place = row.place();
        let document = Document::new(row.id, &[&row.label], &[&row.words], &[&place]);
        (document, Found { id: row.id, label: row.label, place })
    });
    listed.chain(beyond).collect()
}

#[must_use]
pub fn results(s: &State, k: &Kit, query: &str) -> El {
    let (index, rows): (Vec<Document>, Vec<Found>) = documents(s).into_iter().unzip();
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
        let Found { id, label, place } = rows.get(position)?;
        let id = *id;
        Some(
            row()
                .key(format!("result:{position}:{id}"))
                .role("button")
                .label(label.clone())
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(12.0)
                .items_center()
                .radius(8.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| jump(s, id, tx))
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .gap(2.0)
                        .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base).wrap())
                        .child(text(place.clone()).font(k.ty.small).color(k.c.text_faint)),
                )
                .child(icon(&icons::CHEVRON_RIGHT, 16.0).color(k.c.icon_muted)),
        )
    }))
}

/// Opens the category holding `id`, scrolls to the row and marks it.
pub fn jump(s: &mut State, id: &'static str, tx: &mut Tx) {
    let listed = settingsmanifest::entry(id).map(|entry| entry.tab);
    let beyond = || super::beyond().into_iter().find(|row| row.id == id).map(|row| row.tab);
    let Some(tab) = listed.or_else(beyond) else { return };
    open_tab(s, tab, tx);
    s.features.settings.search = TextEdit::new(String::new());
    s.features.settings.highlight = Some(id.to_owned());
    tx.scroll_into_view(id);
}
