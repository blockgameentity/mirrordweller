//! Drawing the friends list's rows.

use rune::{El, PointerPress, TextStyle, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::model::{Facts, Kind, Row};
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Shell, Target};
use crate::state::State;
use crate::store::Friend;
use crate::ui::icons;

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
    let key = match key {
        "favorites" => "side_panel.favorite",
        "online" => "side_panel.online",
        "active" => "side_panel.active",
        "offline" => "side_panel.offline",
        _ => return i18n::t("ui.now.together", "Together"),
    };
    i18n::display(key)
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

/// The line under a friend's name: their own words, then where they are.
/// Under an instance heading the place is said already. Empty means no line.
fn detail(s: &State, sh: &Shell, friend: &Friend, facts: &Facts, grouped: bool) -> String {
    let traveling = facts.location == "traveling";
    let place = if grouped && facts.kind == Kind::Online {
        if traveling { i18n::display("location.traveling") } else { Default::default() }
    } else if traveling {
        super::text::traveling(s, sh, &facts.destination)
    } else if facts.kind == Kind::Online || crate::location::is_real_instance(&facts.location) {
        super::text::place(s, sh, &facts.location)
    } else {
        String::new()
    };
    [friend.status_text.trim(), place.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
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
            detail(s, sh, friend, facts, grouped),
            super::colour::name(sh, friend, k),
            sh.prefs.compact,
        )
    });
    let stay = (facts.kind == Kind::Online)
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
    let sub = (!line.is_empty()).then_some(sub);
    let words = if compact {
        row().gap(6.0).items_center().child(title).children(sub.map(|sub| sub.grow(1.0).w(0.0)))
    } else {
        col().child(title).children(sub)
    };
    let entry = row()
        .key(key)
        .role("button")
        .label(if line.is_empty() { friend.name.clone() } else { format!("{}, {line}", friend.name) })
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
        .children(super::looks::nameplate(s, friend, 8.0))
        .child(super::looks::avatar(s, k, friend, size))
        .child(words.grow(1.0).w(0.0))
        .children(stay.map(|stay| text(stay).font(k.ty.small).color(k.c.text_faint)));
    crate::features::now::motion::blink(s, entry, friend.leaving)
}

/// The heading of an instance several friends share.
pub fn instance(s: &State, k: &Kit, location: &str, count: usize, current: bool) -> El {
    let (world, line) = slice::read(s, |sh| {
        (super::text::world_name(s, location), super::text::place(s, sh, location))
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

