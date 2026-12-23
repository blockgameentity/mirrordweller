//! Search, the date range and the type chips.

use rune::{El, TextEdit, col, spacer};
use rune_kit::{Kit, TextInput};

use super::super::control;
use super::super::prefs::View;
use super::dates;
use crate::ui::ClearWhen as _;
use crate::state::State;
use crate::ui::icons;
use crate::{i18n, ui};

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slice = &s.features.sessions;
    let placeholder = i18n::t("ui.sessions.search", "Search people and worlds");
    let search = TextInput::new(&slice.search)
        .label(placeholder.clone())
        .placeholder(placeholder)
        .leading_icon(&icons::SEARCH)
        .clear_when_filled(&slice.search.text)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.sessions.search })
        .on_submit(|s: &mut State, _tx| {
            let text = s.features.sessions.search.text.clone();
            control::commit_search(s, text);
        })
        .on_change(|s: &mut State, _tx| control::typed(s))
        .build(k)
        .key("sessions-search");
    let mut first = vec![search.grow(1.0).w(0.0).max_w(360.0)];
    if slice.prefs.view == View::Sessions {
        first.push(dates::button(s, k, layer));
    }
    first.push(spacer());

    let filter = slice.prefs.filter();
    let favorites = i18n::display("view.game_log.label.favorites_only");
    let all = i18n::display("view.search.avatar.all");
    let mut chips = vec![
        ui::chip(k, "sessions-chip-favorites", &favorites, filter.favorites_only, |s, _| {
            control::toggle_favorites_only(s);
        }),
        ui::chip(k, "sessions-chip-all", &all, filter.kinds.is_empty(), |s, _| {
            control::set_kinds(s, Vec::new());
        }),
    ];
    for &kind in slice.prefs.kinds_offered() {
        let label = i18n::display(&format!("view.game_log.filters.{kind}"));
        let key = format!("sessions-chip-{kind}");
        chips.push(ui::chip(k, &key, &label, filter.kinds.contains(&kind), move |s, _| {
            control::toggle_kind(s, kind);
        }));
    }
    col()
        .key("sessions-toolbar")
        .w_full()
        .child(ui::filter_bar(first).key("sessions-search-bar").pb(8.0))
        .child(ui::filter_bar(chips).key("sessions-chips").flex_wrap().pb(8.0))
}
