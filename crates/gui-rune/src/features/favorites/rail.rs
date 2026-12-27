//! The list of groups beside a page.

use rune::{col, el, row, text, El, Icon, PointerPress, ScrollSpec, Tx};
use rune_kit::shell::SidebarRow;
use rune_kit::{context_menu, IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use super::groups;
use super::model::{self, GroupView, Src};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub const WIDTH: f32 = 180.0;

fn say(key: &str) -> String {
    i18n::display(key)
}


fn entries(mut menu: Menu, kind: Kind, group: &GroupView) -> Menu {
    let key = group.key.clone();
    let src = group.src;
    let act = |menu: Menu, icon: &'static rune::Icon, label: String, danger: bool, run: fn(&mut State, Kind, &str, &mut Tx)| {
        let key = key.clone();
        menu.item(MenuItem::new(label).icon(icon).danger(danger).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            s.features.favorites.pages[kind as usize].group_menu = None;
            run(s, kind, &key, tx);
        }))
    };
    if src == Src::History {
        menu = act(menu, &icons::REFRESH_CW, say("common.actions.refresh"), false, |s, _, _, _| {
            super::history::load(s);
        });
        return act(menu, &icons::TRASH2, say("common.actions.clear"), true, |s, _, _, _| {
            super::history::ask_clear(s);
        });
    }
    if kind == Kind::World {
        let label = say("view.favorite.share_collection.action.menu");
        menu = if src == Src::Local {
            act(menu, &icons::SHARE2, label, false, |s, _, key, tx| super::share::open(s, Src::Local, key, tx))
        } else {
            act(menu, &icons::SHARE2, label, false, |s, _, key, tx| super::share::open(s, Src::Remote, key, tx))
        };
    }
    let rename = say("view.favorite.rename_tooltip");
    if src == Src::Local {
        menu = act(menu, &icons::PENCIL, rename, false, |s, kind, key, _| {
            groups::start_naming(s, kind, Src::Local, Some(key.to_owned()));
        });
        menu = act(menu, &icons::ARROW_UP, i18n::display("side_panel.settings.custom_tabs.move_up"), false, |s, kind, key, _| {
            groups::shift_local(s, kind, key, false);
        });
        let down = i18n::display("side_panel.settings.custom_tabs.move_down");
        menu = act(menu, &icons::ARROW_DOWN, down, false, |s, kind, key, _| {
            groups::shift_local(s, kind, key, true);
        });
        return act(menu.separator(), &icons::TRASH2, say("common.actions.delete"), true, |s, kind, key, _| {
            groups::ask_delete_local(s, kind, key);
        });
    }
    menu = act(menu, &icons::PENCIL, rename, false, |s, kind, key, _| {
        groups::start_naming(s, kind, Src::Remote, Some(key.to_owned()));
    });
    menu = menu.separator().group_label(say("view.favorite.label.visibility"));
    for visibility in ["public", "friends", "private"] {
        let key = group.key.clone();
        menu = menu.item(
            MenuItem::new(model::visibility_label(visibility))
                .checked(group.visibility == visibility)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    s.features.favorites.pages[kind as usize].group_menu = None;
                    groups::set_visibility(s, kind, &key, visibility);
                }),
        );
    }
    act(menu.separator(), &icons::TRASH2, say("common.actions.clear"), true, |s, kind, key, _| {
        groups::ask_clear_remote(s, kind, key);
    })
}

/// The button that opens a group's menu where it was pressed.
pub fn group_more(k: &Kit, kind: Kind, group: &GroupView, key: &str) -> El {
    let (src, group_key) = (group.src, group.key.clone());
    IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(say("accessibility.more"))
        .on_press_tx(move |s: &mut State, tx| {
            let at = tx
                .press_point()
                .map_or(PointerPress { x: 200.0, y: 200.0 }, |point| point.window());
            s.features.favorites.pages[kind as usize].group_menu =
                Some((src, group_key.clone(), at));
        })
        .build(k)
        .key(key.to_owned())
        .shrink()
}

fn group_row(
    s: &State,
    k: &Kit,
    kind: Kind,
    group: &GroupView,
    on: bool,
    drag: Option<(usize, usize)>,
) -> El {
    let (src, key) = (group.src, group.key.clone());
    let menu_key = key.clone();
    let id = format!("favorite-group-{}-{}", src.key(), group.key);
    let mut line = SidebarRow::new(group.label.clone())
        .detail(group.counted())
        .selected(on)
        .on_select(move |s: &mut State, tx| groups::select(s, kind, src, &key, tx));
    if src != Src::All && on {
        line = line.trailing(group_more(k, kind, group, &format!("{id}-more")));
    }
    if let Some((index, count)) = drag {
        line = line.reorder(
            &s.features.favorites.pages[kind as usize].group_drag,
            index,
            count,
            move |s: &mut State| &mut s.features.favorites.pages[kind as usize].group_drag,
            move |s: &mut State, from, to| groups::move_local(s, kind, from, to),
        );
    }
    let mut line = line.build(k).key(id);
    if group.count == 0 && !on {
        line = line.opacity(0.5);
    }
    let visibility = model::visibility_label(&group.visibility);
    if !visibility.is_empty() {
        line = line.help(format!("{} \u{b7} {visibility}", group.label));
    }
    if src == Src::All {
        return line;
    }
    line.on_secondary_press(move |s: &mut State, press, _| {
        s.features.favorites.pages[kind as usize].group_menu = Some((src, menu_key.clone(), press));
    })
}

fn heading(k: &Kit, title: String, action: Option<El>) -> El {
    row()
        .w_full()
        .h(28.0)
        .pl(8.0)
        .items_center()
        .child(
            text(title)
                .font(k.ty.small_medium)
                .color(k.c.text_faint)
                .truncate()
                .grow(1.0),
        )
        .children(action)
}

fn action(
    k: &Kit,
    key: &str,
    picture: &'static Icon,
    label: String,
    run: impl Fn(&mut State) + 'static,
) -> El {
    IconButton::new(picture)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(run)
        .build(k)
        .key(key.to_owned())
}

fn note(k: &Kit, words: String) -> El {
    text(words).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().px(8.0).pb(4.0)
}

pub fn rail(s: &State, k: &Kit, kind: Kind) -> El {
    let shown = groups::selected(s, kind);
    let is_on = |group: &GroupView| {
        shown.as_ref().is_some_and(|shown| shown.is(group.src, &group.key))
    };
    let remote_title = match kind {
        Kind::Friend => "dialog.favorite.vrchat_favorites",
        Kind::World => "view.favorite.worlds.vrchat_favorites",
        Kind::Avatar => "view.favorite.avatars.vrchat_favorites",
    };
    let local_title = match kind {
        Kind::Friend => "dialog.favorite.local_favorites",
        Kind::World => "view.favorite.worlds.local_favorites",
        Kind::Avatar => "view.favorite.avatars.local_favorites",
    };
    let new_label = if kind == Kind::Avatar {
        "view.favorite.avatars.new_group"
    } else {
        "view.favorite.worlds.new_group"
    };
    let mut list = col().key("favorite-rail").w_full().px(8.0).pb(12.0);
    if kind == Kind::Friend {
        let all = groups::all_group(s, kind);
        list = list.child(group_row(s, k, kind, &all, is_on(&all), None));
    }
    let refresh = action(
        k,
        "favorites-refresh",
        &icons::REFRESH_CW,
        say("common.actions.refresh"),
        move |s| groups::refresh(s, kind),
    );
    list = list.child(heading(k, say(remote_title), Some(refresh)));
    let mut remote = model::remote_groups(s, kind);
    groups::filled_first(&mut remote);
    if remote.is_empty() {
        list = list.child(note(k, say("empty_state.favorite_remote_groups_title")));
    }
    for group in &remote {
        list = list.child(group_row(s, k, kind, group, is_on(group), None));
    }
    let new = action(k, "favorites-new-group", &icons::PLUS, say(new_label), move |s| {
        groups::start_naming(s, kind, Src::Local, None);
    });
    list = list.child(el().h(12.0)).child(heading(k, say(local_title), Some(new)));
    let local = model::local_groups(s, kind);
    if local.is_empty() {
        list = list.child(note(k, say("empty_state.favorite_local_groups_title")));
    }
    let count = local.len();
    for (index, group) in local.iter().enumerate() {
        list = list.child(group_row(s, k, kind, group, is_on(group), Some((index, count))));
    }
    if kind == Kind::Avatar {
        let history = groups::history_group(s);
        list = list
            .child(el().h(12.0))
            .child(group_row(s, k, kind, &history, is_on(&history), None));
    }
    col().w(WIDTH).h_full().min_h(0.0).scroll(ScrollSpec::default()).child(list)
}

pub fn group_context(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
    let pressed = s.features.favorites.pages[kind as usize].group_menu.as_ref();
    let found = pressed.and_then(|(src, key, _)| {
        groups::all(s, kind).into_iter().find(|group| group.is(*src, key))
    });
    let press = pressed.map(|(_, _, press)| *press).filter(|_| found.is_some());
    let anchor = el().key("favorite-group-anchor");
    let mut menu = context_menu("favorite-group", anchor, press).on_close(move |s: &mut State| {
        s.features.favorites.pages[kind as usize].group_menu = None;
    });
    if let Some(group) = found {
        menu = entries(menu, kind, &group);
    }
    menu.build(k, layer)
}
