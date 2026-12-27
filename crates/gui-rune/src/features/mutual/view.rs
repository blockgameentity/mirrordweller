//! The page: the tools above, the graph with its states, and the side panel.

use rune::{col, el, row, text, El, Tx};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, TextInput};

use super::{canvas, card, fetch, legend, load};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub(super) fn key(name: &str) -> String {
    i18n::display(&format!("view.charts.mutual_friend.{name}"))
}

pub(super) fn actions(s: &State, k: &Kit) -> Vec<El> {
    vec![
        IconButton::new(&icons::REFRESH_CW)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .label(i18n::t("ui.mutual.reload", "Reload graph"))
            .help(i18n::t("ui.mutual.reload", "Reload graph"))
            .disabled(s.features.mutual.loading)
            .on_press(load::reload)
            .build(k)
            .key("mutual-reload"),
        IconButton::new(&icons::SETTINGS)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .label(key("settings.title"))
            .help(key("settings.title"))
            .on_press(|s: &mut State| s.features.mutual.settings_open = true)
            .build(k)
            .key("mutual-settings"),
    ]
}

/// Below this the legend goes under the graph.
const NARROW: f32 = 760.0;

/// From this width its parts stand beside each other there.
const WIDE: f32 = 640.0;

/// How tall the legend grows there; the graph has the rest.
const LEGEND: f32 = 300.0;

pub(super) fn build(s: &State, k: &Kit) -> El {
    // Under the graph where both do not fit beside each other, or where the page is so
    // tall that the graph would only lose width to it.
    let width = crate::shell::page_width(s);
    let under = width < NARROW || crate::shell::is_portrait(s);
    let body = if under { col() } else { row().items_stretch() };
    let panel = panel(s, k, under && width >= WIDE).map(|it| if under { it.w_full().grow(2.0).h(0.0).max_h(LEGEND) } else { it.w(232.0) });
    let stage = if under { stage(s, k).w_full().grow(3.0).h(0.0) } else { stage(s, k) };
    let body = body
        .key("mutual-body")
        .gap(12.0)
        .px(crate::ui::edge())
        .pb(16.0)
        .child(stage)
        .children(panel);
    crate::ui::page("mutual", Some(bar(s, k)), body)
}

fn fetch_button(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let button = if slice.progress.running() {
        let cancelling = slice.progress.cancelling();
        Button::new(key(if cancelling { "actions.cancelling" } else { "actions.stop_fetching" }))
            .variant(ButtonVariant::Neutral)
            .disabled(cancelling)
            .on_press(fetch::cancel)
    } else {
        let again = slice.snapshot.as_ref().is_some_and(|snapshot| !snapshot.meta.is_empty());
        Button::new(key(if again { "actions.fetch_again" } else { "actions.start_fetch" }))
            .disabled(s.store.me().is_empty())
            .on_press(fetch::start)
    };
    button.build(k).key("mutual-fetch")
}

fn bar(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let search = TextInput::new(&slice.search)
        .label(key("actions.find_friend"))
        .placeholder(key("actions.find_friend"))
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|s: &mut State| &mut s.features.mutual.search)
        .on_change(|s: &mut State, tx: &mut Tx| search_changed(s, tx))
        .build(k);
    let mut bar = crate::ui::filter_bar([
        fetch_button(s, k),
        crate::ui::search_box(search.key("mutual-search"), 240.0),
    ]);
    if !slice.search.text.is_empty() {
        bar = bar.child(
            Button::new(i18n::display("common.actions.clear"))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(|s: &mut State, tx: &mut Tx| {
                    s.features.mutual.search = Default::default();
                    search_changed(s, tx);
                })
                .build(k)
                .key("mutual-search-clear"),
        );
    }
    // On a phone the search has that room.
    if !crate::ui::phone() {
        bar = bar.child(rune::spacer().key("mutual-room"));
    }
    if slice.progress.running() {
        bar = bar.child(progress(s, k));
    } else if slice.laying_out {
        bar = bar.child(text(key("progress.laying_out")).font(k.ty.small).color(k.c.text_muted).key("mutual-laying-out"));
    }
    bar
}

fn progress(s: &State, k: &Kit) -> El {
    let progress = &s.features.mutual.progress;
    let words = format!(
        "{} {}/{}",
        key("progress.fetching"),
        progress.processed,
        progress.total
    );
    col()
        .key("mutual-progress")
        .w(220.0)
        .gap(3.0)
        .child(text(words.clone()).font(k.ty.small).color(k.c.text_muted))
        .child(
            row()
                .role("progressbar")
                .label(words)
                .w(220.0)
                .h(4.0)
                .radius(2.0)
                .fill(k.c.surface_raised)
                .child(el().size(220.0 * progress.fraction(), 4.0).radius(2.0).fill(k.c.icon_accent)),
        )
}

fn search_changed(s: &mut State, tx: &mut Tx) {
    s.features.mutual.filters.search_query = s.features.mutual.search.text.clone();
    load::refilter(s);
    load::frame_shown(s, tx);
}

pub(super) fn clear_filters(s: &mut State, tx: &mut Tx) {
    s.features.mutual.search = Default::default();
    s.features.mutual.filters = Default::default();
    load::refilter(s);
    load::frame_shown(s, tx);
}

/// The graph, or what stands in for it.
fn stage(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let frame = col()
        .key("mutual-stage")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .on_layout(|s: &mut State, rect| s.features.mutual.pane = [rect[2], rect[3]]);
    let content = if slice.scene.graph.nodes.is_empty() {
        if slice.loading || slice.laying_out {
            let words = if slice.loading {
                i18n::display("view.charts.loading.loading_mutual_graph_snapshot")
            } else {
                key("progress.laying_out")
            };
            crate::ui::empty(k, &icons::REFRESH_CW, &words, "", None)
        } else if !slice.error.is_empty() {
            crate::ui::empty(
                k,
                &icons::USERS,
                &i18n::display("view.charts.error.mutual_graph_failed_to_load"),
                &slice.error,
                Some(
                    Button::new(i18n::display("common.action.retry"))
                        .on_press(load::reload)
                        .build(k)
                        .key("mutual-retry"),
                ),
            )
        } else {
            crate::ui::empty(
                k,
                &icons::USERS,
                &i18n::display("empty_state.mutual_friends_title"),
                &i18n::display("empty_state.mutual_friends_description"),
                Some(
                    Button::new(i18n::display("empty_state.load_mutual_friends"))
                        .disabled(s.store.me().is_empty() || slice.progress.running())
                        .on_press(fetch::start)
                        .build(k)
                        .key("mutual-load"),
                ),
            )
        }
    } else if !slice.shown.iter().any(|shown| *shown) {
        crate::ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display("view.charts.empty.no_graph_nodes_match_the_current_search"),
            &i18n::display("view.charts.label.try_a_broader_search_term_or_clear_the_node_filter"),
            Some(
                Button::new(key("actions.clear_filters"))
                    .on_press_tx(clear_filters)
                    .build(k)
                    .key("mutual-clear-filters"),
            ),
        )
    } else {
        canvas::build(s, k)
    };
    frame.child(content)
}

/// The legend and, above it, whoever is selected.
fn panel(s: &State, k: &Kit, wide: bool) -> Option<El> {
    if s.features.mutual.scene.graph.nodes.is_empty() {
        return None;
    }
    Some(
        col()
            .key("mutual-panel")
            .min_h(0.0)
            .gap(12.0)
            .scroll(rune::ScrollSpec::default())
            .children(card::build(s, k))
            .child(legend::build(s, k, wide)),
    )
}
