use super::*;

/// `SearchEmptyState`: the panel a tab shows before it has searched, or when
/// the search found nothing.
pub(super) fn empty_state(p: &Palette, tab: Tab, searched: bool) -> El {
    let (title_key, description_key) = if searched {
        ("empty_state.search_no_results", "empty_state.search_try_another")
    } else {
        match tab {
            Tab::User => ("empty_state.search_user_title", "empty_state.search_user_description"),
            Tab::World => ("empty_state.search_world_title", "empty_state.search_world_description"),
            Tab::Avatar => ("empty_state.search_avatar_title", "empty_state.search_avatar_description"),
            Tab::Group => ("empty_state.search_group_title", "empty_state.search_group_description"),
        }
    };
    col()
        .key(format!("search-empty-{}", tab.key()))
        .w_full()
        .padding(space::S3)
        .gap(space::S1)
        .center()
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text(crate::i18n::display(title_key))
                .font(type_::BODY)
                .color(p.theme.text),
        )
        .child(
            text(crate::i18n::display(description_key))
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        )
}

/// `SearchControlBand`: the tab strip, the search field and the page's view
/// options.
pub(super) fn control_band(s: &crate::State, p: &Palette) -> El {
    let active = PageTab::parse(&s.search_page_tab);
    let mut tabs = row().key("search-tabs").w_full().gap(space::S2).items_center();
    for tab in PageTab::ALL {
        let selected = tab == active;
        let key = tab.key().to_owned();
        tabs = tabs.child(
            text(key.clone())
                .key(format!("search-tab-{key}"))
                .role("tab")
                .label(key.clone())
                .checked(selected)
                .focusable(true)
                .padding(space::S1)
                .radius(radius::SM)
                .font(type_::LABEL)
                .fill(if selected { p.theme.hover } else { p.theme.card })
                .color(if selected { p.accent } else { p.theme.text_secondary })
                .on_press(move |s: &mut crate::State| {
                    s.search_page_tab = key.clone();
                    s.search_searched = false;
                }),
        );
    }
    let mut search = row()
        .key("search-control")
        .w_full()
        .gap(space::S2)
        .items_center()
        .child(
            text_input(&s.search_query, TextStyle::new(13.0, 400.0))
                .key("search-input")
                .label(crate::i18n::display("view.search.search_placeholder"))
                .single_line()
                .grow(1.0)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .placeholder(crate::i18n::display("view.search.search_placeholder"), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.search_query),
        )
        .child(
            text(crate::i18n::display("common.actions.search"))
                .key("search-submit")
                .role("button")
                .label(crate::i18n::display("common.actions.search"))
                .focusable(true)
                .padding(space::S1)
                .radius(radius::SM)
                .font(type_::LABEL)
                .color(p.theme.text)
                .on_press(|s: &mut crate::State| s.search_searched = true),
        )
        .child(
            text(crate::i18n::display("common.actions.clear"))
                .key("search-clear")
                .role("button")
                .label(crate::i18n::display("empty_state.clear_search"))
                .focusable(!s.search_query.text.is_empty())
                .padding(space::S1)
                .radius(radius::SM)
                .font(type_::LABEL)
                .color(p.theme.text_secondary)
                .on_press(|s: &mut crate::State| {
                    s.search_query = TextEdit::default();
                    s.search_searched = false;
                }),
        );
    // The view options belong to the tab that has them.
    if let Some(kind) = active.kind() {
        match kind {
            Tab::User => {
                let on = s.search_sort_by_last_logged_in;
                search = search.child(
                    text(crate::i18n::display("view.search.user.sort_by_last_logged_in"))
                        .key("search-sort-last-login")
                        .role("checkbox")
                        .label(crate::i18n::display("view.search.user.sort_by_last_logged_in"))
                        .checked(on)
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if on { p.accent } else { p.theme.text_secondary })
                        .on_press(|s: &mut crate::State| {
                            s.search_sort_by_last_logged_in = !s.search_sort_by_last_logged_in;
                        }),
                );
            }
            Tab::World => {
                let on = s.search_include_community_labs;
                search = search.child(
                    text(crate::i18n::display("view.search.world.community_lab"))
                        .key("search-include-labs")
                        .role("checkbox")
                        .label(crate::i18n::display("view.search.world.community_lab"))
                        .checked(on)
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if on { p.accent } else { p.theme.text_secondary })
                        .on_press(|s: &mut crate::State| {
                            s.search_include_community_labs = !s.search_include_community_labs;
                        }),
                );
            }
            _ => {}
        }
    }
    col().key("search-band").w_full().gap(space::S2).child(tabs).child(search)
}

/// The page: the control band and the active tab's panel.
#[must_use]
pub fn page(s: &crate::State, p: &Palette) -> Vec<El> {
    let active = PageTab::parse(&s.search_page_tab);
    let mut out = vec![control_band(s, p)];
    match active {
        PageTab::Hot => out.push(hot_panel(s, p)),
        PageTab::Kind(kind) => {
            if !s.search_searched {
                out.push(empty_state(p, kind, false));
                return out;
            }
            let rows = filter_rows(&s.search_results, &s.search_query.text);
            if rows.is_empty() {
                out.push(empty_state(p, kind, true));
                return out;
            }
            let mut list = if kind == Tab::World || kind == Tab::Avatar {
                row().key("search-results").w_full().gap(space::S2)
            } else {
                col().key("search-results").w_full().gap(1.0)
            };
            for entry in &rows {
                list = list.child(card(p, kind, entry));
            }
            out.push(list);
            out.push(
                row()
                    .key("search-pagination")
                    .w_full()
                    .gap(space::S2)
                    .items_center()
                    .child(
                        text(format!("{} per page", s.search_sizes.get(kind)))
                            .font(type_::MONO_CAPTION)
                            .color(p.theme.text_secondary),
                    ),
            );
        }
    }
    out
}

/// The `hot` panel: the trending worlds, which need no query.
pub(super) fn hot_panel(s: &crate::State, p: &Palette) -> El {
    if s.search_results.is_empty() {
        return empty_state(p, Tab::World, false);
    }
    let mut list = col().key("search-hot").w_full().gap(space::S2);
    for entry in &s.search_results {
        list = list.child(card(p, Tab::World, entry));
    }
    list
}

#[cfg(test)]
#[path = "searchpage_tests.rs"]
mod tests;
