//! `FeedSearchBox`, ported from
//! `src/features/feed/components/FeedSearchBox.tsx`.
//!
//! The search box is a combobox whose chips are the friends the feed is scoped
//! to. The candidate list puts the already-selected friends first, then the
//! roster matches, capped at [`MAX_FRIEND_CANDIDATES`].

use rune::tok::{radius, space, type_};
use rune::{El, TextStyle, col, el, row, spacer, text, text_input};

use crate::state::State;
use crate::theme::Palette;

/// `MAX_FRIEND_CANDIDATES`.
pub const MAX_FRIEND_CANDIDATES: usize = 50;

/// `view.feed.search_scope.aria_label`.
pub const ARIA_LABEL: &str = "view.feed.search_scope.aria_label";
/// `view.feed.search_placeholder`.
pub const PLACEHOLDER: &str = "view.feed.search_placeholder";
/// `common.actions.clear`.
pub const CLEAR: &str = "common.actions.clear";
/// `view.feed.search_scope.no_friends`.
pub const NO_FRIENDS: &str = "view.feed.search_scope.no_friends";

/// A candidate the list can offer: the friend's id and the name it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub user_id: String,
    pub display_name: String,
}

/// `candidateIds`: the selected friends whose name matches, then the roster
/// matches in roster order, up to the cap. A friend with no display name never
/// matches, as the component's guard returns false for it.
#[must_use]
pub fn candidates(
    roster: &[Candidate],
    scoped: &[String],
    draft: &str,
) -> Vec<String> {
    let query = draft.trim().to_lowercase();
    let matches_query = |user_id: &str| {
        roster
            .iter()
            .find(|friend| friend.user_id == user_id)
            .map(|friend| {
                !friend.display_name.is_empty()
                    && (query.is_empty()
                        || friend.display_name.to_lowercase().contains(&query))
            })
            .unwrap_or(false)
    };
    // The selection keeps its own order, filtered by the query.
    let mut out: Vec<String> = scoped
        .iter()
        .filter(|user_id| matches_query(user_id))
        .cloned()
        .collect();
    for friend in roster {
        if out.len() >= MAX_FRIEND_CANDIDATES {
            break;
        }
        if scoped.contains(&friend.user_id) || !matches_query(&friend.user_id) {
            continue;
        }
        out.push(friend.user_id.clone());
    }
    out
}

/// The name a chip or an item shows: the friend's display name, or the id when
/// the roster has no name for it.
#[must_use]
pub fn resolve_name(roster: &[Candidate], user_id: &str) -> String {
    roster
        .iter()
        .find(|friend| friend.user_id == user_id)
        .map(|friend| friend.display_name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| user_id.to_owned())
}

/// The box: the search glyph, the chips of the scoped friends, the field, the
/// clear button and the date filter at the trailing edge.
#[must_use]
pub fn box_(
    s: &State,
    p: &Palette,
    roster: &[Candidate],
    scoped: &[String],
    on_scope_change: fn(&mut State, &[String]),
) -> El {
    let mut chips = row().items_center().gap(space::S1);
    for user_id in scoped {
        chips = chips.child(
            el()
                .key(format!("feed-search-chip-{user_id}"))
                .role("button")
                .label(resolve_name(roster, user_id))
                .focusable(true)
                .padding(1.0)
                .radius(radius::SM)
                .fill(p.theme.control_off)
                .child(
                    text(resolve_name(roster, user_id))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    let has_any = !scoped.is_empty() || !s.feed_search.text.is_empty();
    let mut group = row()
        .key("feed-search-box")
        .items_center()
        .gap(space::S1)
        .padding(space::S1)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border);
    group = group.child(
        text(if s.feed_searching { "*" } else { "?" }.to_owned())
            .key("feed-search-icon")
            .font(type_::MONO_CAPTION)
            .color(p.theme.text_secondary),
    );
    group = group
        .child(chips)
        .child(
            text_input(
                &s.feed_search,
                TextStyle::new(13.0, 400.0),
            )
            .key("feed-search-field")
            .role("searchbox")
            .label(ARIA_LABEL.to_owned())
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .color(p.theme.text)
            .placeholder(PLACEHOLDER.to_owned(), p.theme.text_secondary)
            .on_edit(crate::toolbar_controls::feed_field),
        );
    if has_any {
        group = group.child(
            text("x".to_owned())
                .key("feed-search-clear")
                .role("button")
                .label(CLEAR.to_owned())
                .focusable(true)
                .size(16.0, 16.0)
                .center()
                .radius(radius::SM)
                .color(p.theme.text_secondary)
                // `onScopeChange([])` then `onClearSearch()`.
                .on_press(move |s: &mut State| {
                    on_scope_change(s, &[]);
                    s.feed_search.text.clear();
                }),
        );
    }
    group
}

/// The dropdown under the box: the candidates, the no-friends message when the
/// list is empty, and the "search all" footer while a query is typed.
#[must_use]
pub fn dropdown(
    s: &State,
    p: &Palette,
    roster: &[Candidate],
    scoped: &[String],
    on_pick: fn(&mut State, &str),
) -> Option<El> {
    if !s.feed_search_open {
        return None;
    }
    let list = candidates(roster, scoped, &s.feed_search.text);
    let mut panel = col().key("feed-search-dropdown").w(240.0).gap(1.0);
    if list.is_empty() {
        panel = panel.child(
            text(NO_FRIENDS.to_owned())
                .key("feed-search-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    for user_id in &list {
        panel = panel.child(
            row()
                .key(format!("feed-search-item-{user_id}"))
                .role("menuitem")
                .label(resolve_name(roster, user_id))
                .focusable(true)
                .w_full()
                .h(32.0)
                .px(space::S2)
                .items_center()
                .gap(space::S2)
                .radius(radius::SM)
                .child(
                    text(resolve_name(roster, user_id))
                        .font(type_::LABEL)
                        .color(p.theme.text),
                )
                .child(spacer())
                .on_press({
                    let user_id = user_id.clone();
                    move |s: &mut State| on_pick(s, &user_id)
                }),
        );
    }
    let draft = s.feed_search.text.trim();
    if !draft.is_empty() {
        panel = panel.child(
            row()
                .key("feed-search-all")
                .items_center()
                .gap(space::S1)
                .border(1.0, p.theme.separator)
                .child(
                    text(crate::i18n::display("view.feed.search_scope.search_all"))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text("⏎".to_owned())
                        .key("feed-search-commit")
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    Some(
        el()
            .key("feed-search-layer")
            .w(240.0)
            .padding(space::S1)
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, p.theme.card_border)
            .child(panel),
    )
}

#[cfg(test)]
#[path = "feedsearch_tests.rs"]
mod tests;
