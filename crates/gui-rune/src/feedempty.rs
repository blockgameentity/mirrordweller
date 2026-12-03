//! `FeedEmptyState` and `FeedFirstRunTip`, ported from
//! `src/features/feed/components/{FeedEmptyState,FeedFirstRunTip}.tsx`.
//!
//! The empty state has two shapes: with filters on it offers to clear them, and
//! otherwise it explains what the feed is. The first-run tip is the alert a
//! brand-new account sees until it is dismissed.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, spacer, text};

use crate::state::State;
use crate::theme::Palette;

/// `WELCOME_SEEN_CONFIG_KEY`.
pub const WELCOME_SEEN_KEY: &str = "onboarding_welcome_seen";

/// Whether the feed has any filter narrowing it, which the empty state reads to
/// decide which of its two messages to show.
#[must_use]
pub fn has_active_filters(s: &State) -> bool {
    !s.feed_filters.is_empty()
        || s.feed_favorites_only
        || !s.feed_search.text.trim().is_empty()
        || !s.feed_date_from.text.trim().is_empty()
        || !s.feed_date_to.text.trim().is_empty()
}

/// `FeedEmptyState`: `variant="table"` either way.
#[must_use]
pub fn empty(s: &State, p: &Palette) -> El {
    if has_active_filters(s) {
        let body = col()
            .key("feed-empty-header")
            .w_full()
            .items_center()
            .gap(space::S1)
            .child(
                text(crate::i18n::display("view.feed.empty.no_feed_rows_match_the_current_filters"))
                    .key("feed-empty-title")
                    .font(type_::BODY)
                    .color(p.theme.text),
            )
            .child(
                text(crate::i18n::display("empty_state.clear_search_and_filters"))
                    .key("feed-empty-clear")
                    .role("button")
                    .label(crate::i18n::display("empty_state.clear_search_and_filters"))
                    .focusable(true)
                    .padding(space::S1)
                    .radius(radius::SM)
                    .color(p.accent)
                    // Clearing is what the link does: every filter goes.
                    .on_press(|s: &mut State| {
                        s.feed_filters.clear();
                        s.feed_favorites_only = false;
                        s.feed_search.text.clear();
                        s.feed_date_from.text.clear();
                        s.feed_date_to.text.clear();
                    }),
            );
        return el()
            .key("feed-empty")
            .w_full()
            .min_h(crate::page_scaffold::EmptyVariant::Table.min_height())
            .padding(space::S6)
            .center()
            .radius(radius::LG)
            .border(1.0, p.theme.card_border)
            .border_dash(4.0, 4.0)
            .child(body);
    }
    crate::page_scaffold::empty_state(
        "feed-empty",
        p,
        crate::page_scaffold::EmptyVariant::Table,
        "empty_state.feed_title",
        "empty_state.feed_description",
        Some("R"),
    )
}

/// `useFirstRunTipVisibility`: the tip only shows for an account with no feed
/// rows that has not dismissed it.
#[must_use]
pub fn first_run_visible(s: &State) -> bool {
    s.signed_in && !s.feed_welcome_seen && s.feed_rows.is_empty()
}

/// `FeedFirstRunTip`: the alert, its two import buttons and its dismiss action.
#[must_use]
pub fn first_run_tip(s: &State, p: &Palette) -> Option<El> {
    if !first_run_visible(s) {
        return None;
    }
    let mut actions = row()
        .key("feed-first-run-actions")
        .items_center()
        .gap(space::S1)
        .pt(space::S1)
        .child(
            text(crate::i18n::display(
                "view.settings.advanced.advanced_ui.import_recovery.import_from_vrcx",
            ))
            .key("feed-first-run-import")
            .role("button")
            .label(crate::i18n::display(
                "view.settings.advanced.advanced_ui.import_recovery.import_from_vrcx",
            ))
            .focusable(true)
            .h(28.0)
            .px(space::S2)
            .center()
            .radius(radius::SM)
            .border(1.0, p.theme.card_border)
            .color(p.theme.text),
        );
    // The game-log import only exists on a host that can read the logs.
    if s.game_log_import_supported {
        actions = actions.child(
            text(crate::i18n::display(
                "view.settings.advanced.advanced_ui.import_recovery.game_log.label",
            ))
            .key("feed-first-run-gamelog")
            .role("button")
            .label(crate::i18n::display(
                "view.settings.advanced.advanced_ui.import_recovery.game_log.label",
            ))
            .focusable(true)
            .h(28.0)
            .px(space::S2)
            .center()
            .radius(radius::SM)
            .border(1.0, p.theme.card_border)
            .color(p.theme.text),
        );
    }
    Some(
        col()
            .key("feed-first-run-tip")
            .role("status")
            .w_full()
            .padding(space::S2)
            .gap(space::S1)
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, p.theme.card_border)
            .child(
                text(crate::i18n::display("view.feed.first_run_tip.title"))
                    .key("feed-first-run-title")
                    .font(type_::BODY)
                    .color(p.theme.text),
            )
            .child(
                text(crate::i18n::display(if s.game_log_import_supported {
                    "view.feed.first_run_tip.description"
                } else {
                    "view.feed.first_run_tip.description_without_logs"
                }))
                .key("feed-first-run-description")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
            )
            .child(
                row()
                    .w_full()
                    .items_center()
                    .gap(space::S1)
                    .child(actions)
                    .child(spacer())
                    .child(
                        text(crate::i18n::display("view.feed.first_run_tip.dismiss"))
                            .key("feed-first-run-dismiss")
                            .role("button")
                            .label(crate::i18n::display("view.feed.first_run_tip.dismiss"))
                            .focusable(true)
                            .h(28.0)
                            .px(space::S2)
                            .center()
                            .radius(radius::SM)
                            .color(p.theme.text_secondary)
                            .on_press(|s: &mut State| s.feed_welcome_seen = true),
                    ),
            ),
    )
}

#[cfg(test)]
#[path = "feedempty_tests.rs"]
mod tests;
