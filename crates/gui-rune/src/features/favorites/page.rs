//! A favorites page: the rail, the toolbar and the items of the chosen group.

use rune::{col, el, row, text, El, Key, ScrollSpec, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use super::items::{self, Item};
use super::model::Src;
use super::{bar, cards, groups, menus, order, rail};
use crate::favorites::{Density, Kind};
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{empty, icons, loading, page as frame};

/// Cards or rows drawn before "Show more".
const PAGE: usize = 120;

/// What the page lists right now, in order.
#[must_use]
pub fn visible(s: &State, kind: Kind) -> Vec<Item> {
    match s.features.favorites.pages[kind as usize].query() {
        Some(query) => items::matching(s, kind, &query),
        None => groups::selected(s, kind)
            .map(|group| items::of_group(s, kind, &group))
            .unwrap_or_default(),
    }
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let body = match blocked(s, k, kind) {
        Some(state) => state,
        None => row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(rail::rail(s, k, layer, kind))
            .child(main(s, k, layer, kind)),
    };
    let body = body.on_key(move |s: &mut State, event, _tx| {
        let page = &mut s.features.favorites.pages[kind as usize];
        if event.key != Key::Escape || page.selected.is_empty() {
            return false;
        }
        page.clear_selection();
        true
    });
    frame(&format!("favorites-{}", kind.key()), Some(bar::toolbar(s, k, layer, kind)), body)
}

/// The spinner or the failure, while there is no group at all to show.
fn blocked(s: &State, k: &Kit, kind: Kind) -> Option<El> {
    let load = &s.store.favorites.load;
    if *load == Load::Ready || !groups::all(s, kind).iter().all(|g| g.src == Src::History) {
        return None;
    }
    loading(k, load, move |s: &mut State, _| groups::refresh(s, kind))
}

fn header(s: &State, k: &Kit, kind: Kind, count: usize) -> El {
    let page = &s.features.favorites.pages[kind as usize];
    let group = groups::selected(s, kind);
    let title = match (&page.query(), &group) {
        (Some(_), _) => i18n::display_with(
            if count == 1 {
                "view.favorites.dynamic.search_results_singular"
            } else {
                "view.favorites.dynamic.search_results_plural"
            },
            &[("count", &count.to_string())],
        ),
        (None, Some(group)) => format!("{}  {}", group.label, group.counted()),
        (None, None) => i18n::display("view.favorites.empty.no_group_selected"),
    };
    let mut head = row().w_full().h(32.0).px(8.0).gap(8.0).items_center().child(
        text(title).font(k.ty.ui_medium).color(k.c.text_base).truncate().grow(1.0),
    );
    if order::allowed(s, kind) {
        let label = if page.ordering {
            "view.favorite.order.exit_edit"
        } else {
            "view.favorite.order.edit"
        };
        head = head.child(
            Button::new(i18n::display(label))
                .variant(ButtonVariant::Ghost)
                .on_press_tx(move |s: &mut State, tx| order::toggle(s, kind, tx))
                .build(k)
                .key("favorites-order")
                .shrink(),
        );
    }
    head
}

fn main(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let shown = visible(s, kind);
    let page = &s.features.favorites.pages[kind as usize];
    let ordering = page.ordering && order::allowed(s, kind);
    let mut main = col().grow(1.0).h_full().min_w(0.0).min_h(0.0).pr(12.0);
    if kind == Kind::World && !s.features.favorites.prefs.coachmark_seen {
        main = main.child(coachmark(k));
    }
    main = main.child(header(s, k, kind, shown.len()));
    if !ordering && !page.selected.is_empty() {
        main = main.child(bar::selection(s, k, layer, kind, &shown));
    }
    if ordering {
        return main.child(order::view(k, kind, &shown));
    }
    if shown.is_empty() {
        return main.child(nothing(s, k, kind));
    }
    let searching = page.query().is_some();
    let limit = page.shown.max(PAGE);
    let dense = kind == Kind::Friend
        || s.features.favorites.prefs.density[kind as usize] == Density::Compact;
    let mut list = if dense {
        col().w_full().gap(2.0)
    } else {
        row().w_full().px(8.0).gap(10.0).flex_wrap().items_start()
    };
    for item in shown.iter().take(limit) {
        list = list.child(if dense {
            cards::line(s, k, layer, kind, item, searching)
        } else {
            cards::card(s, k, layer, kind, item, searching)
        });
    }
    let mut scroll = col().key("favorite-items").w_full().pb(16.0).gap(10.0).child(list);
    if shown.len() > limit {
        scroll = scroll.child(
            row().justify_center().child(
                Button::new(i18n::t("ui.favorites.show_more", "Show more"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(move |s: &mut State| {
                        s.features.favorites.pages[kind as usize].shown = limit + PAGE;
                    })
                    .build(k)
                    .key("favorites-more"),
            ),
        );
    }
    let menu = menus::context(s, k, layer, kind, &shown);
    main.child(
        col()
            .key(format!("favorite-scroll-{}", kind.key()))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(scroll),
    )
    .child(menu)
}

fn nothing(s: &State, k: &Kit, kind: Kind) -> El {
    let searching = s.features.favorites.pages[kind as usize].query().is_some();
    let content = if searching {
        let clear = Button::new(i18n::display("empty_state.clear_search"))
            .variant(ButtonVariant::Neutral)
            .on_press_tx(move |s: &mut State, tx| {
                s.features.favorites.pages[kind as usize].search = TextEdit::default();
                super::synced(s, tx);
            })
            .build(k)
            .key("favorites-clear-search");
        empty(
            k,
            &icons::SEARCH,
            &i18n::display("common.no_matching_records"),
            &i18n::display("view.favorite.label.try_a_different_search_term"),
            Some(clear),
        )
    } else {
        nothing_kept(s, k, kind)
    };
    el().w_full().grow(1.0).min_h(0.0).child(content)
}

fn nothing_kept(s: &State, k: &Kit, kind: Kind) -> El {
    let Some(group) = groups::selected(s, kind) else {
        return empty(
            k,
            &icons::STAR,
            &i18n::display("view.favorites.empty.no_group_selected"),
            &i18n::display("empty_state.favorite_choose_group_description"),
            None,
        );
    };
    let kept = &s.features.favorites.local[kind as usize].load;
    if group.src == Src::Local && *kept == Load::Loading {
        return loading(k, kept, |_, _| {}).unwrap_or_else(el);
    }
    let stem = match (group.src, kind) {
        (Src::History, _) => "empty_state.avatar_history",
        (_, Kind::Friend) => "empty_state.favorite_friends",
        (_, Kind::World) => "empty_state.favorite_worlds",
        (_, Kind::Avatar) => "empty_state.favorite_avatars",
    };
    let (label, tab) = match kind {
        Kind::Friend => ("empty_state.find_more_friends", "user"),
        Kind::World => ("empty_state.find_more_worlds", "world"),
        Kind::Avatar => ("empty_state.find_more_avatars", "avatar"),
    };
    let find = Button::new(i18n::display(label))
        .variant(ButtonVariant::Neutral)
        .icon(&icons::SEARCH)
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            tab.clone_into(&mut s.search_page_tab);
            crate::shell::go(s, Route::Search, tx);
        })
        .build(k)
        .key("favorites-find-more");
    empty(
        k,
        &icons::STAR,
        &i18n::display(&format!("{stem}_title")),
        &i18n::display(&format!("{stem}_description")),
        Some(find),
    )
}

/// Told once: a group of worlds can be shared.
fn coachmark(k: &Kit) -> El {
    let words = |key: &str| {
        i18n::display(&format!("view.favorite.share_collection.coachmark.{key}"))
    };
    row()
        .key("favorites-coachmark")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(words("title")).font(k.ty.ui_medium).color(k.c.text_base))
                .child(text(words("description")).font(k.ty.small).color(k.c.text_muted).wrap()),
        )
        .child(
            Button::new(words("dismiss"))
                .variant(ButtonVariant::Ghost)
                .on_press(super::prefs::dismiss_coachmark)
                .build(k)
                .key("favorites-coachmark-dismiss")
                .shrink(),
        )
}
