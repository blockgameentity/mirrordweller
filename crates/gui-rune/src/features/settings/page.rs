//! The settings page: categories on the left, the chosen one on the right,
//! search across all of them on top.

use rune::{El, ScrollSpec, TextEdit, Tx, col, row, text};
use rune_kit::{Kit, TextInput};

use super::control::control;
use super::{custom, rows};
use crate::i18n;
use crate::settingsmanifest::{self, Context, Entry, TABS};
use crate::state::State;
use crate::ui;

const CATEGORIES: f32 = 182.0;
/// The narrowest a column of settings gets.
const CARD: f32 = 520.0;

/// What this machine and build can show.
#[must_use]
pub fn context(s: &State) -> Context {
    Context {
        platform: settingsmanifest::host_platform(),
        game_log_ingest: s.features.settings.facts.game_log,
        update_check_disabled_build: crate::release::updates_off(),
    }
}

/// Whether a row shows: the host has it and what it depends on is on.
#[must_use]
pub fn shown(s: &State, entry: &Entry) -> bool {
    if entry.card_id == "notifications.desktop_widget" && !s.features.settings.facts.desktop_widget {
        return false;
    }
    settingsmanifest::ancestors(entry).iter().all(|parent| match control(parent.id) {
        super::control::Control::Switch { key, inverted } => {
            s.features.settings.prefs.bool(key) != inverted
        }
        _ => true,
    })
}

#[must_use]
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    if let Some(waiting) = ui::loading(k, &s.features.settings.load, |s, _tx| super::hydrate(s)) {
        return waiting;
    }
    let query = s.features.settings.search.text.trim().to_owned();
    let content = if query.is_empty() {
        tab_body(s, k, layer)
    } else {
        col().w_full().max_w(760.0).child(super::search::results(s, k, &query))
    };
    let search = TextInput::new(&s.features.settings.search)
        .label(i18n::display("view.settings.search.placeholder"))
        .placeholder(i18n::display("view.settings.search.placeholder"))
        .width(Some(320.0))
        .on_edit(|s: &mut State| &mut s.features.settings.search)
        .build(k)
        .key("settings-search");
    let body = row()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(8.0)
        .child(categories(s, k))
        .child(
            col()
                .key(format!("settings-scroll:{}", s.features.settings.tab()))
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .scroll(ScrollSpec::default())
                .child(col().w_full().px(8.0).pb(24.0).child(content)),
        );
    ui::page("settings", Some(ui::filter_bar([search])), body)
}

fn categories(s: &State, k: &Kit) -> El {
    let active = s.features.settings.tab();
    col()
        .key("settings-categories")
        .w(CATEGORIES)
        .h_full()
        // The list starts on the same edge as the title and the search box.
        .pl(20.0)
        .pr(8.0)
        .gap(2.0)
        .scroll(ScrollSpec::default())
        .children(TABS.iter().map(|(tab, key)| {
            let tab = *tab;
            let label = i18n::display(key);
            // While searching, the results come from every category.
            let on = tab == active && s.features.settings.search.text.trim().is_empty();
            row()
                .key(format!("tab:{tab}"))
                .role("button")
                .label(label.clone())
                .w_full()
                .min_h(30.0)
                .px(10.0)
                .items_center()
                .radius(6.0)
                .fill(if on { k.c.surface_raised } else { rune::Color::TRANSPARENT })
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| open_tab(s, tab, tx))
                .child(
                    text(label)
                        .font(k.ty.ui)
                        .color(if on { k.c.text_base } else { k.c.text_muted })
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
        }))
}

/// Shows a category and loads what only it needs.
pub fn open_tab(s: &mut State, tab: &'static str, tx: &mut Tx) {
    s.features.settings.tab = Some(tab);
    s.features.settings.search = TextEdit::new(String::new());
    s.features.settings.highlight = None;
    s.ui.open = None;
    custom::load_tab(s, tab, tx);
}

fn tab_body(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let tab = s.features.settings.tab();
    let context = context(s);
    let mut body = col().w_full().gap(4.0);
    let mut cards = Vec::new();
    if s.features.settings.restart_pending {
        body = body.child(custom::restart_banner(k));
    }
    // First, or nobody finds it: this category is several screens long.
    if tab == "interface" {
        cards.push((2.0, custom::interface::themes(s, k)));
    }
    if tab == "system" {
        cards.push((3.0, custom::app::card(k)));
    }
    for card in settingsmanifest::cards_of(tab) {
        let mut children = Vec::new();
        for entry in settingsmanifest::visible_card_entries(card.id, context) {
            if !shown(s, &entry) {
                continue;
            }
            let control = control(entry.id);
            match rows::entry_row(k, s, layer, &entry, control) {
                Some(row) => children.push(row),
                None => children.extend(custom::row(s, k, layer, &entry)),
            }
        }
        children.extend(custom::card_extra(s, k, layer, card.id));
        if !children.is_empty() {
            let tall = children.len() as f32 + 1.0;
            cards.push((tall, ui::section(k, &i18n::display(card.title_key), children)));
        }
    }
    if let Some(extra) = custom::tab_extra(s, k, layer, tab) {
        cards.push((4.0, extra));
    }
    let width = crate::shell::page_width(s) - CATEGORIES - 24.0;
    body.child(ui::flow::columns(width, CARD, cards))
}
