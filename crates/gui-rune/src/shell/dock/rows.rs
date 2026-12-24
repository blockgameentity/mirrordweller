//! Drawing the friends list's rows.

use rune::{El, PointerPress, TextStyle, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::model::{Facts, Kind, Row};
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Target};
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
            crate::ui::motion::chevron(open, 12.0, k.c.icon_faint),
        )
        .child(text(label).font(k.ty.small_medium).color(k.c.text_faint))
}

fn context(s: &mut State, target: Target, at: PointerPress) {
    slice::edit_ui(s, |sh| {
        sh.context = Some(Context { target, at });
        sh.submenu = None;
        sh.hover = None;
    });
}

fn world_row(k: &Kit, glyph: &'static rune::Icon, tint: rune::Color, world: &super::text::WorldPlace) -> El {
    let min_name = (world.name.chars().count() as f32 * 5.5).min(130.0);
    row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(icon(glyph, 11.0).color(tint))
        .child(
            text(world.name.clone())
                .font(k.ty.small_medium)
                .color(k.c.text_base)
                .truncate()
                .shrink()
                .min_w(min_name),
        )
        .children((!world.meta.is_empty()).then(|| {
            text(format!("· {}", world.meta))
                .font(k.ty.small)
                .color(k.c.text_faint)
                .truncate()
                .shrink()
                .min_w(0.0)
        }))
}

fn locked_label(place: &super::text::PlaceInfo) -> Option<String> {
    match place {
        super::text::PlaceInfo::Private => Some(i18n::display("location.private")),
        super::text::PlaceInfo::AgeRestricted => {
            Some(i18n::display("dialog.user.info.instance_age_restricted"))
        }
        _ => None,
    }
}

fn right_meta(
    k: &Kit,
    locked: Option<String>,
    stay: Option<String>,
    over_plate: bool,
) -> Option<El> {
    if locked.is_none() && stay.is_none() {
        return None;
    }
    let mut tag = row().gap(3.0).items_center();
    if let Some(label) = locked {
        let shown = match stay {
            Some(ref time) => format!("{label} · {time}"),
            None => label,
        };
        tag = tag
            .child(icon(&icons::LOCK, 10.0).color(k.c.icon_faint))
            .child(text(shown).font(k.ty.small).color(k.c.text_faint));
    } else if let Some(time) = stay {
        tag = tag.child(text(time).font(k.ty.small).color(k.c.text_faint));
    }
    if over_plate {
        tag = tag.px(5.0).py(1.0).radius(4.0).fill(k.c.bg_deep.alpha(0.72));
    }
    Some(tag)
}

fn place_line(k: &Kit, place: &super::text::PlaceInfo) -> Option<El> {
    match place {
        super::text::PlaceInfo::None => None,
        super::text::PlaceInfo::World(world) => {
            Some(world_row(k, &icons::MAP_PIN, k.c.icon_muted, world))
        }
        super::text::PlaceInfo::Traveling(Some(world)) => {
            Some(world_row(k, &icons::ARROW_RIGHT, k.c.text_accent, world))
        }
        super::text::PlaceInfo::Traveling(None) => Some(
            row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(icon(&icons::ARROW_RIGHT, 11.0).color(k.c.text_accent))
                .child(
                    text(i18n::display("location.traveling"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate(),
                ),
        ),
        super::text::PlaceInfo::Private | super::text::PlaceInfo::AgeRestricted => {
            let label = locked_label(place)?;
            Some(
                row()
                    .w_full()
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::LOCK, 10.0).color(k.c.icon_faint))
                    .child(text(label).font(k.ty.small).color(k.c.text_faint).truncate()),
            )
        }
    }
}

fn compact_secondary(
    k: &Kit,
    status: &str,
    place: &super::text::PlaceInfo,
) -> (Option<El>, bool) {
    match place {
        super::text::PlaceInfo::World(world) => (
            Some(
                row()
                    .grow(1.0)
                    .w(0.0)
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::MAP_PIN, 10.0).color(k.c.icon_muted))
                    .child(
                        text(world.name.clone())
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .truncate()
                            .grow(1.0)
                            .w(0.0),
                    ),
            ),
            false,
        ),
        super::text::PlaceInfo::Traveling(Some(world)) => (
            Some(
                row()
                    .grow(1.0)
                    .w(0.0)
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::ARROW_RIGHT, 10.0).color(k.c.text_accent))
                    .child(
                        text(world.name.clone())
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .truncate()
                            .grow(1.0)
                            .w(0.0),
                    ),
            ),
            false,
        ),
        super::text::PlaceInfo::Traveling(None) => (
            Some(
                row()
                    .grow(1.0)
                    .w(0.0)
                    .gap(4.0)
                    .items_center()
                    .child(icon(&icons::ARROW_RIGHT, 10.0).color(k.c.text_accent))
                    .child(
                        text(i18n::display("location.traveling"))
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .truncate()
                            .grow(1.0)
                            .w(0.0),
                    ),
            ),
            false,
        ),
        super::text::PlaceInfo::Private | super::text::PlaceInfo::AgeRestricted => {
            if !status.is_empty() {
                (
                    Some(
                        text(status.to_owned())
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .truncate()
                            .grow(1.0)
                            .w(0.0),
                    ),
                    true,
                )
            } else {
                let label = locked_label(place).unwrap_or_default();
                (
                    Some(
                        row()
                            .grow(1.0)
                            .w(0.0)
                            .gap(3.0)
                            .items_center()
                            .child(icon(&icons::LOCK, 10.0).color(k.c.icon_faint))
                            .child(
                                text(label)
                                    .font(k.ty.small)
                                    .color(k.c.text_faint)
                                    .truncate()
                                    .grow(1.0)
                                    .w(0.0),
                            ),
                    ),
                    false,
                )
            }
        }
        super::text::PlaceInfo::None => (
            (!status.is_empty()).then(|| {
                text(status.to_owned())
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .truncate()
                    .grow(1.0)
                    .w(0.0)
            }),
            false,
        ),
    }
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
    let show_location =
        facts.kind == Kind::Online || crate::location::is_real_instance(&facts.location);
    let (place, color, compact) = slice::read(s, |sh| {
        (
            super::text::place_info(
                s,
                sh,
                &facts.location,
                &facts.destination,
                show_location,
                grouped,
            ),
            super::colour::name(sh, friend, k),
            sh.prefs.compact,
        )
    });
    let stay = (facts.kind == Kind::Online)
        .then(|| facts.since_ms.map(|at| super::text::duration(crate::shell::sync::now_ms() - at)))
        .flatten();
    let status = friend.status_text.trim();
    let place_summary = place.summary();
    let accessible = [friend.name.as_str(), status, place_summary.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let (menu_id, hover_id, hover_key) = (friend.id.clone(), friend.id.clone(), key.clone());
    let plate = super::looks::nameplate(s, k, friend, 8.0);
    let over_plate = plate.is_some();
    let size = if compact { 24.0 } else { 30.0 };

    let (words, trailing, three_lines) = if compact {
        let min_name = (friend.name.chars().count() as f32 * 6.0).min(110.0);
        let title = text(friend.name.clone())
            .font(k.ty.ui_compact)
            .color(color)
            .truncate()
            .shrink()
            .min_w(min_name);
        let (secondary, compact_lock) = compact_secondary(k, status, &place);
        let mut right = row().gap(4.0).items_center();
        let has_right = compact_lock || stay.is_some();
        if compact_lock {
            right = right.child(icon(&icons::LOCK, 10.0).color(k.c.icon_faint));
        }
        if let Some(time) = stay {
            right = right.child(text(time).font(k.ty.small).color(k.c.text_faint));
        }
        let trailing = has_right.then(|| {
            if over_plate {
                right.px(5.0).py(1.0).radius(4.0).fill(k.c.bg_deep.alpha(0.72))
            } else {
                right
            }
        });
        let line = row().gap(6.0).items_center().child(title).children(secondary);
        (line, trailing, false)
    } else {
        // When a friend has a custom status and is in Private / Age-restricted,
        // keep the row a compact two lines by moving the subtle lock tag to the
        // top-right header instead of mashing `status · Private` together.
        let inline_lock = (!status.is_empty()).then(|| locked_label(&place)).flatten();
        let header_meta = right_meta(k, inline_lock.clone(), stay, over_plate);
        let header = row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(
                text(friend.name.clone())
                    .font(k.ty.ui_medium)
                    .color(color)
                    .truncate()
                    .grow(1.0)
                    .w(0.0),
            )
            .children(header_meta);
        let status_line = (!status.is_empty()).then(|| {
            text(status.to_owned()).font(k.ty.small).color(k.c.text_muted).truncate()
        });
        let location_line = if inline_lock.is_some() { None } else { place_line(k, &place) };
        let three_lines = status_line.is_some() && location_line.is_some();
        let stack = col()
            .gap(2.0)
            .child(header)
            .children(status_line)
            .children(location_line);
        (stack, None, three_lines)
    };

    let mut entry = row()
        .key(key)
        .role("button")
        .label(accessible)
        .w_full()
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            slice::edit_ui(s, |sh| sh.hover = None);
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
        .children(plate)
        .child(super::looks::avatar(s, k, friend, size))
        .child(words.grow(1.0).w(0.0))
        .children(trailing);
    entry = if compact {
        entry.h(32.0)
    } else {
        entry.py(5.0).min_h(if three_lines { 60.0 } else { 44.0 })
    };
    crate::features::now::motion::blink(s, entry, friend.leaving)
}

/// The heading of an instance several friends share.
pub fn instance(s: &State, k: &Kit, location: &str, count: usize, current: bool) -> El {
    let (world, detail) = slice::read(s, |sh| match super::text::world_place(s, sh, location) {
        Some(place) => (place.name, place.meta),
        None => (super::text::world_name(s, location), super::text::place(s, sh, location)),
    });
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
                .children((!detail.is_empty()).then(|| {
                    text(detail).font(k.ty.small).color(k.c.text_muted).truncate()
                })),
        )
        .child(text(friends).font(k.ty.small_medium).color(k.c.text_muted))
        .key(format!("instance-{tag}"))
}

/// Draws one row of the list.
pub fn build(
    s: &State,
    k: &Kit,
    item: &Row,
    who: Option<(&Friend, &Facts)>,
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
        Row::Friend { grouped, me, .. } => match who {
            Some((friend, facts)) => person(s, k, item.key(), friend, facts, *grouped, *me),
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

