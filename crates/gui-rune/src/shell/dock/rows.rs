//! Drawing the friends list's rows.

use rune::{El, PointerPress, TextStyle, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::model::{Facts, Kind, Row};
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Shell, Target};
use crate::state::State;
use crate::store::Friend;
use crate::ui::{self, icons};

/// What a press on a section header toggles.
pub fn toggle_section(s: &mut State, key: &str) {
    let (stored, open) = slice::edit(s, |sh| {
        let open = &mut sh.sections;
        match key {
            "favorites" => {
                open.favorites = !open.favorites;
                ("isFriendsGroupFavorites", open.favorites)
            }
            "online" => {
                open.online = !open.online;
                ("isFriendsGroupOnline", open.online)
            }
            "active" => {
                open.active = !open.active;
                ("isFriendsGroupActive", open.active)
            }
            "offline" => {
                open.offline = !open.offline;
                ("isFriendsGroupOffline", open.offline)
            }
            _ => {
                open.same_instance = !open.same_instance;
                // This one row stores whether it is collapsed.
                ("sidebarGroupByInstanceCollapsed", !open.same_instance)
            }
        }
    });
    crate::shell::config::set_flag(s, stored, open);
}

fn section_title(key: &str) -> String {
    i18n::display(match key {
        "favorites" => "side_panel.favorite",
        "online" => "side_panel.online",
        "active" => "side_panel.active",
        "offline" => "side_panel.offline",
        _ => "side_panel.same_instance",
    })
}

/// A heading that folds its rows away.
pub fn header(k: &Kit, key: String, title: &str, count: Option<usize>, open: bool) -> El {
    let label = count.map_or_else(|| title.to_owned(), |n| format!("{title}  {n}"));
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .expanded(open)
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .child(
            icon(if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, 12.0)
                .color(k.c.icon_faint),
        )
        .child(text(label).font(k.ty.small_medium).color(k.c.text_faint))
}

fn context(s: &mut State, target: Target, at: PointerPress) {
    slice::edit(s, |sh| {
        sh.context = Some(Context { target, at });
        sh.submenu = None;
        sh.hover = None;
    });
}

/// The line under a friend's name, and whether it is about a place.
fn detail(sh: &Shell, friend: &Friend, facts: &Facts, grouped: bool) -> String {
    let stay = facts.since_ms.map(|at| super::text::duration(crate::shell::sync::now_ms() - at));
    let traveling = facts.location == "traveling";
    if grouped && facts.kind == Kind::Online {
        let time = stay.unwrap_or_else(|| "-".to_owned());
        return if traveling {
            format!("{} · {time}", i18n::display("location.traveling"))
        } else {
            time
        };
    }
    let real = crate::location::is_real_instance(&facts.location);
    if traveling {
        return super::text::traveling(sh, &facts.destination);
    }
    if facts.kind == Kind::Online || real {
        let place = super::text::place(sh, &facts.location);
        if !place.is_empty() {
            return place;
        }
    }
    friend.status_text.clone()
}

/// One person in the list.
pub fn person(
    s: &State,
    k: &Kit,
    key: String,
    friend: &Friend,
    facts: &Facts,
    grouped: bool,
    me: bool,
) -> El {
    let (line, color, compact) = slice::read(s, |sh| {
        (
            detail(sh, friend, facts, grouped),
            super::colour::name(sh, friend, s.dark, k.c.text_base),
            sh.prefs.compact,
        )
    });
    // In a grouped row the line is the time already.
    let stay = (!grouped && facts.kind == Kind::Online)
        .then(|| facts.since_ms.map(|at| super::text::duration(crate::shell::sync::now_ms() - at)))
        .flatten();
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let (menu_id, hover_id, hover_key) = (friend.id.clone(), friend.id.clone(), key.clone());
    let size = if compact { 24.0 } else { 30.0 };
    let title = text(friend.name.clone())
        .font(if compact { k.ty.ui_compact } else { k.ty.ui_medium })
        .color(color)
        .truncate();
    let sub = text(line.clone()).font(k.ty.small).color(k.c.text_muted).truncate();
    let words = if compact {
        row().gap(6.0).items_center().child(title).child(sub.grow(1.0).w(0.0))
    } else {
        col().child(title).child(sub)
    };
    row()
        .key(key)
        .role("button")
        .label(format!("{}, {line}", friend.name))
        .w_full()
        .h(if compact { 32.0 } else { 44.0 })
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            slice::edit(s, |sh| sh.hover = None);
            crate::shell::inspect(s, Entity::User, &id, &name, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            let target = if me { Target::Myself } else { Target::Friend(menu_id.clone()) };
            context(s, target, at);
        })
        .on_hover_change(move |s: &mut State, over, _tx| {
            if !me {
                super::hover::change(s, &hover_id, &hover_key, over);
            }
        })
        .child(ui::avatar(s, k, friend, size))
        .child(words.grow(1.0).w(0.0))
        .children(stay.map(|stay| text(stay).font(k.ty.small).color(k.c.text_faint)))
}

/// The heading of an instance several friends share.
pub fn instance(s: &State, k: &Kit, location: &str, count: usize, current: bool) -> El {
    let (world, line) = slice::read(s, |sh| {
        (super::text::world_name(sh, location), super::text::place(sh, location))
    });
    let detail = line.strip_prefix(&world).map_or(line.as_str(), |rest| rest.trim_start_matches(" · "));
    let tag = location.to_owned();
    let menu = location.to_owned();
    let world_id = crate::location::parse_location(location).world_id;
    let title = world.clone();
    let friends = format!("{count}");
    row()
        .key(format!("instance-{location}"))
        .role("button")
        .label(format!("{world}, {detail}, {friends}"))
        .w_full()
        .h(40.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::World, &world_id, &title, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            context(s, Target::Instance(menu.clone()), at);
        })
        .child(
            icon(if current { &icons::MAP_PINNED } else { &icons::MAP_PIN }, 14.0)
                .color(if current { k.c.text_accent } else { k.c.icon_muted }),
        )
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(world).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(detail.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .child(text(friends).font(k.ty.small_medium).color(k.c.text_muted))
        .key(format!("instance-{tag}"))
}

/// Draws one row of the list.
pub fn build(
    s: &State,
    k: &Kit,
    item: &Row,
    person_of: impl Fn(&str) -> Option<(Friend, Facts)>,
) -> El {
    match item {
        Row::Section { key, count, open } => {
            let key = *key;
            header(k, format!("section-{key}"), &section_title(key), *count, *open)
                .on_press(move |s: &mut State| toggle_section(s, key))
        }
        Row::FavoriteGroup { label, count } => row()
            .key(item.key())
            .w_full()
            .h(24.0)
            .px(12.0)
            .items_center()
            .child(text(label.clone()).font(k.ty.small).color(k.c.text_muted).truncate())
            .child(spacer())
            .child(text(count.to_string()).font(k.ty.small).color(k.c.text_faint)),
        Row::Instance { location, count, current } => instance(s, k, location, *count, *current),
        Row::Friend { id, grouped, me, .. } => match person_of(id) {
            Some((friend, facts)) => person(s, k, item.key(), &friend, &facts, *grouped, *me),
            None => el().key(item.key()).h(0.0),
        },
        Row::Message(key) => col()
            .key(item.key())
            .w_full()
            .px(12.0)
            .py(16.0)
            .child(
                text(i18n::display(key))
                    .font(TextStyle::new(12.0, 400.0))
                    .color(k.c.text_muted)
                    .wrap(),
            ),
    }
}

