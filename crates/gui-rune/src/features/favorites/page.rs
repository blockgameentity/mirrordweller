//! A favorites page: the rail or group picker, the toolbar and the chosen group.

use rune::{col, el, row, text, El, Key, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuItem};

use super::items::{self, Item};
use super::model::Src;
use super::{bar, groups, list, menus, order, rail};
use crate::favorites::{Kind, SortValue};
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{empty, icons, loading, page as frame};

/// Below this width the rail gives way to a group picker in the header.
const NARROW: f32 = 560.0;

/// Friends are listed by whether they can be joined, unless ordered by hand.
fn by_state(s: &State, kind: Kind) -> bool {
    kind == Kind::Friend
        && !s.features.favorites.pages[kind as usize].ordering
        && s.features.favorites.prefs.sort[kind as usize] != SortValue::Custom
}

/// What the page lists right now, in order.
#[must_use]
pub fn visible(s: &State, kind: Kind) -> Vec<Item> {
    let mut shown = match s.features.favorites.pages[kind as usize].query() {
        Some(query) => items::matching(s, kind, &query),
        None => groups::selected(s, kind)
            .map(|group| items::of_group(s, kind, &group))
            .unwrap_or_default(),
    };
    if by_state(s, kind) {
        shown.sort_by_key(|item| item.rank);
    }
    shown
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let laid_out = s.features.favorites.pages[kind as usize].width;
    // The first frame goes by the room the page will have.
    let width = if laid_out > 0.0 { laid_out } else { crate::shell::page_width(s) };
    let narrow = width > 0.0 && width < NARROW;
    let body = match blocked(s, k, kind) {
        Some(state) => state,
        None => {
            let mut body = row().w_full().h_full().min_h(0.0);
            if !narrow {
                body = body.child(rail::rail(s, k, kind));
            }
            let used = if narrow { 0.0 } else { rail::WIDTH };
            let room = if width > 0.0 { width - used } else { 600.0 };
            body.child(main(s, k, layer, kind, narrow, room))
                .child(rail::group_context(s, k, layer, kind))
        }
    };
    let body = body
        .key("favorites-body")
        .on_layout(move |s: &mut State, rect: [f32; 4]| {
            let page = &mut s.features.favorites.pages[kind as usize];
            if (page.width - rect[2]).abs() > 0.5 {
                page.width = rect[2];
            }
        })
        .on_key(move |s: &mut State, event, _tx| {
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
    let none = groups::all(s, kind).iter().all(|g| matches!(g.src, Src::History | Src::All));
    if *load == Load::Ready || !none {
        return None;
    }
    loading(k, load, move |s: &mut State, _| groups::refresh(s, kind))
}

/// The group picker of a narrow window.
fn picker(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind, label: String) -> El {
    let id = "favorites-group-picker";
    let trigger = Button::new(label)
        .icon(&icons::FOLDER)
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut State| s.ui.toggle(id))
        .build(k)
        .key(id);
    let mut menu = Menu::new(id)
        .trigger(trigger)
        .open(s.ui.is_open(id))
        .on_close(|s: &mut State| s.ui.open = None);
    let chosen = groups::selected(s, kind);
    let mut listed = groups::all(s, kind);
    groups::filled_first(&mut listed);
    for group in listed {
        let on = chosen.as_ref().is_some_and(|it| it.is(group.src, &group.key));
        let (src, key) = (group.src, group.key.clone());
        let place = if src == Src::Local {
            format!(" \u{b7} {}", i18n::display("dialog.favorite_import.label.local"))
        } else {
            String::new()
        };
        menu = menu.item(
            MenuItem::new(format!("{} ({}){place}", group.label, group.counted()))
                .checked(on)
                .on_select_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    groups::select(s, kind, src, &key, tx);
                }),
        );
    }
    menu = menu
        .separator()
        .item(MenuItem::new(i18n::display("view.favorite.worlds.new_group")).icon(&icons::PLUS).on_select_tx(
            move |s: &mut State, _| groups::start_naming(s, kind, Src::Local, None),
        ))
        .item(MenuItem::new(i18n::display("common.actions.refresh")).icon(&icons::REFRESH_CW).on_select_tx(
            move |s: &mut State, _| {
                s.ui.open = None;
                groups::refresh(s, kind);
            },
        ));
    menu.build(k, layer)
}

fn header(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    count: usize,
    narrow: bool,
) -> El {
    let page = &s.features.favorites.pages[kind as usize];
    let group = groups::selected(s, kind);
    let searching = page.query().is_some();
    let title = if searching {
        i18n::display_with(
            if count == 1 {
                "view.favorites.dynamic.search_results_singular"
            } else {
                "view.favorites.dynamic.search_results_plural"
            },
            &[("count", &count.to_string())],
        )
    } else {
        group.as_ref().map_or_else(
            || i18n::display("view.favorites.empty.no_group_selected"),
            |group| format!("{}  {}", group.label, group.counted()),
        )
    };
    let mut head = row().w_full().h(if narrow { 44.0 } else { 36.0 }).px(if narrow { crate::ui::edge() } else { 8.0 }).gap(8.0).items_center();
    if narrow && !searching {
        head = head.child(picker(s, k, layer, kind, title)).child(el().grow(1.0));
    } else {
        head = head.child(
            text(title).font(k.ty.ui_medium).color(k.c.text_base).truncate().grow(1.0),
        );
    }
    if order::allowed(s, kind) {
        let label = if page.ordering {
            "view.favorite.order.exit_edit"
        } else {
            "view.favorite.order.edit"
        };
        head = head.child(
            Button::new(i18n::display(label))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx| order::toggle(s, kind, tx))
                .build(k)
                .key("favorites-order")
                .shrink(),
        );
    }
    let grouped = group.filter(|group| group.src != Src::All);
    if let Some(group) = grouped.filter(|_| narrow && !searching) {
        head = head.child(rail::group_more(k, kind, &group, "favorites-header-group"));
    }
    head
}

fn main(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    narrow: bool,
    width: f32,
) -> El {
    let shown = visible(s, kind);
    let page = &s.features.favorites.pages[kind as usize];
    let ordering = page.ordering && order::allowed(s, kind);
    let mut main = col().grow(1.0).h_full().min_w(0.0).min_h(0.0).pr(4.0);
    if kind == Kind::World && !s.features.favorites.prefs.coachmark_seen {
        let edge = if narrow { crate::ui::edge() } else { 8.0 };
        main = main.child(col().key("coachmark-room").w_full().px(edge).pb(6.0).child(coachmark(k)));
    }
    main = main.child(header(s, k, layer, kind, shown.len(), narrow).key("favorites-head"));
    if !ordering && !page.selected.is_empty() {
        main = main.child(bar::selection(s, k, layer, kind, &shown));
    }
    let menu = menus::context(s, k, layer, kind, &shown);
    if ordering {
        return main.child(order::view(s, k, kind, &shown)).child(menu);
    }
    if shown.is_empty() {
        return main.child(nothing(s, k, kind).key("favorites-none"));
    }
    let searching = page.query().is_some();
    let headed = by_state(s, kind);
    main.child(list::view(s, kind, shown, searching, headed, width - 4.0)).child(menu)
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
                .child(text(words("description")).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()),
        )
        .child(
            Button::new(words("dismiss"))
                .variant(ButtonVariant::Neutral)
                .on_press(super::prefs::dismiss_coachmark)
                .build(k)
                .key("favorites-coachmark-dismiss")
                .shrink(),
        )
}
