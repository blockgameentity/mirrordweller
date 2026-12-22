//! The list of groups beside a page.

use rune::{col, el, icon, row, text, El, Icon, ScrollSpec, Tx};
use rune_kit::{context_menu, IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use super::groups;
use super::model::{self, GroupView, Src};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;


fn say(key: &str) -> String {
    i18n::display(key)
}

fn visibility_icon(visibility: &str) -> Option<&'static Icon> {
    match visibility {
        "public" => Some(&icons::GLOBE),
        "friends" => Some(&icons::USERS),
        "private" => Some(&icons::LOCK),
        _ => None,
    }
}

fn entries(mut menu: Menu, s: &State, kind: Kind, group: &GroupView) -> Menu {
    let key = group.key.clone();
    let src = group.src;
    let act = |menu: Menu, label: String, danger: bool, run: fn(&mut State, Kind, &str, &mut Tx)| {
        let key = key.clone();
        menu.item(MenuItem::new(label).danger(danger).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            s.features.favorites.pages[kind as usize].group_menu = None;
            run(s, kind, &key, tx);
        }))
    };
    if src == Src::History {
        menu = act(menu, say("common.actions.refresh"), false, |s, _, _, _| {
            super::history::load(s);
        });
        return act(menu, say("common.actions.clear"), true, |s, _, _, _| {
            super::history::ask_clear(s);
        });
    }
    if kind == Kind::World {
        let label = say("view.favorite.share_collection.action.menu");
        menu = if src == Src::Local {
            act(menu, label, false, |s, _, key, tx| super::share::open(s, Src::Local, key, tx))
        } else {
            act(menu, label, false, |s, _, key, tx| super::share::open(s, Src::Remote, key, tx))
        };
    }
    let rename = say("view.favorite.rename_tooltip");
    if src == Src::Local {
        menu = act(menu, rename, false, |s, kind, key, _| {
            groups::start_naming(s, kind, Src::Local, Some(key.to_owned()));
        });
        menu = act(menu, i18n::t("ui.favorites.move_up", "Move up"), false, |s, kind, key, _| {
            groups::shift_local(s, kind, key, false);
        });
        let down = i18n::t("ui.favorites.move_down", "Move down");
        menu = act(menu, down, false, |s, kind, key, _| {
            groups::shift_local(s, kind, key, true);
        });
        return act(menu.separator(), say("common.actions.delete"), true, |s, kind, key, _| {
            groups::ask_delete_local(s, kind, key);
        });
    }
    menu = act(menu, rename, false, |s, kind, key, _| {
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
    let _ = s;
    act(menu.separator(), say("common.actions.clear"), true, |s, kind, key, _| {
        groups::ask_clear_remote(s, kind, key);
    })
}

fn group_row(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    kind: Kind,
    group: &GroupView,
    on: bool,
) -> El {
    let (src, key) = (group.src, group.key.clone());
    let menu_key = key.clone();
    let id = format!("favorite-group-{}-{}", src.key(), group.key);
    let mut name = row().gap(6.0).items_center().grow(1.0).min_w(0.0).child(
        text(group.label.clone()).font(k.ty.ui).color(k.c.text_base).truncate(),
    );
    if let Some(picture) = visibility_icon(&group.visibility) {
        name = name.child(icon(picture, 12.0).color(k.c.icon_faint).shrink());
    }
    let open_key = format!("{id}-menu");
    let toggled = open_key.clone();
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(say("common.actions.more"))
        .help(say("common.actions.more"))
        .on_press(move |s: &mut State| s.ui.toggle(&toggled))
        .build(k)
        .key(format!("{id}-more"));
    let open = s.ui.is_open(&open_key);
    let mut menu = Menu::new(open_key)
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        menu = entries(menu, s, kind, group);
    }
    let fill = if on { k.c.surface_raised } else { rune::Color::TRANSPARENT };
    row()
        .key(id)
        .role("button")
        .label(group.label.clone())
        .w_full()
        .h(32.0)
        .pl(8.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .fill(fill)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| groups::select(s, kind, src, &key, tx))
        .on_secondary_press(move |s: &mut State, press, _| {
            s.features.favorites.pages[kind as usize].group_menu =
                Some((src, menu_key.clone(), press));
        })
        .child(name)
        .child(text(group.counted()).font(k.ty.small).color(k.c.text_muted).shrink())
        .child(menu.build(k, layer))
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
    text(words).font(k.ty.small).color(k.c.text_muted).wrap().px(8.0).pb(4.0)
}

pub fn rail(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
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
    let mut list = col().key("favorite-rail").w_full().gap(2.0).px(8.0).pb(12.0);
    let refresh = action(
        k,
        "favorites-refresh",
        &icons::REFRESH_CW,
        say("common.actions.refresh"),
        move |s| groups::refresh(s, kind),
    );
    list = list.child(heading(k, say(remote_title), Some(refresh)));
    let remote = model::remote_groups(s, kind);
    if remote.is_empty() {
        list = list.child(note(k, say("empty_state.favorite_remote_groups_title")));
    }
    for group in &remote {
        list = list.child(group_row(s, k, layer, kind, group, is_on(group)));
    }
    let new = action(k, "favorites-new-group", &icons::PLUS, say(new_label), move |s| {
        groups::start_naming(s, kind, Src::Local, None);
    });
    list = list.child(el().h(12.0)).child(heading(k, say(local_title), Some(new)));
    let local = model::local_groups(s, kind);
    if local.is_empty() {
        list = list.child(note(k, say("empty_state.favorite_local_groups_title")));
    }
    for group in &local {
        list = list.child(group_row(s, k, layer, kind, group, is_on(group)));
    }
    if kind == Kind::Avatar {
        let history = groups::history_group(s);
        list = list
            .child(el().h(12.0))
            .child(group_row(s, k, layer, kind, &history, is_on(&history)));
    }
    col()
        .w(172.0)
        .h_full()
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(list)
        .child(group_context(s, k, layer, kind))
}

fn group_context(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind) -> El {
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
        menu = entries(menu, s, kind, &group);
    }
    menu.build(k, layer)
}
