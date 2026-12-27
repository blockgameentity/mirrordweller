//! One line of the list: a group you belong to, or one waiting on an answer.

use rune::{El, Phase, Tx, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, Menu};

use super::actions::{self, Answer};
use super::{GroupRow, Kind, Room, load};
use crate::entitydialog::Kind as Entity;
use crate::features::groups::widgets::{icon_button, item, more, picture, words};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub const ROW: f32 = 48.0;

fn detail(group: &GroupRow) -> String {
    let members = group.member_count.map(|count| {
        i18n::display_with(
            "host.tools_dialogs.group_moderation.member_count",
            &[("count", &count.to_string())],
        )
    });
    [Some(group.code()).filter(|code| !code.is_empty()), members]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn visibility_label(value: &str) -> String {
    let key = match value {
        "friends" => "dialog.group.actions.visibility_friends",
        "hidden" => "dialog.group.actions.visibility_hidden",
        _ => "dialog.group.actions.visibility_everyone",
    };
    i18n::display(key)
}

pub const VISIBILITIES: [&str; 3] = ["visible", "friends", "hidden"];

/// The visibility choices as menu rows, ticking `current`.
pub fn visibility_items(
    mut list: Menu,
    current: Option<&str>,
    pick: impl Fn(&mut State, &'static str) + Clone + 'static,
) -> Menu {
    for value in VISIBILITIES {
        let pick = pick.clone();
        let entry = item(&visibility_label(value), move |s, _| pick(s, value));
        list = list.item(match current {
            Some(current) => entry.checked(current == value),
            None => entry,
        });
    }
    list
}

fn mark(_k: &Kit, key: &str, picture: &'static rune::Icon, label: &str, color: rune::Color) -> El {
    el()
        .key(key.to_owned())
        .label(label.to_owned())
        .help(label.to_owned())
        .size(20.0, 20.0)
        .center()
        .child(icon(picture, 14.0).color(color))
}

/// The handle that reorders by dragging, with buttons for one step.
fn mover(k: &Kit, id: &str, position: usize) -> El {
    let dragged = id.to_owned();
    let (up, down) = (id.to_owned(), id.to_owned());
    let handle = row()
        .key(format!("drag-{id}"))
        .label(i18n::display("view.my_groups.order_hint"))
        .h(28.0)
        .px(2.0)
        .gap(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_drag(move |s: &mut State, drag, _| {
            let mine = &mut s.features.groups.mine;
            match drag.phase {
                Phase::Up => {
                    mine.drag = None;
                    if !drag.cancelled() {
                        load::shift(s, &dragged, (drag.dy / ROW).round() as i64);
                    }
                }
                _ => mine.drag = Some((dragged.clone(), drag.dy)),
            }
        })
        .child(icon(&icons::GRIP_VERTICAL, 14.0).color(k.c.icon_faint))
        .child(text(position.to_string()).font(k.ty.small).color(k.c.text_muted).w(24.0));
    row()
        .items_center()
        .child(handle)
        .child(icon_button(
            k,
            &format!("up-{id}"),
            &icons::CHEVRON_UP,
            &i18n::display("side_panel.settings.custom_tabs.move_up"),
            move |s, _| load::shift(s, &up, -1),
        ))
        .child(icon_button(
            k,
            &format!("down-{id}"),
            &icons::CHEVRON_DOWN,
            &i18n::display("side_panel.settings.custom_tabs.move_down"),
            move |s, _| load::shift(s, &down, 1),
        ))
}

fn inspect(group: &GroupRow) -> impl Fn(&mut State, &mut Tx) + 'static {
    let (id, title) = (group.id.clone(), group.title().to_owned());
    move |s, tx| crate::shell::inspect(s, Entity::Group, &id, &title, tx)
}

fn base(k: &Kit, key: &str, label: &str) -> El {
    row()
        .key(key.to_owned())
        .label(label.to_owned())
        .w_full()
        .h(ROW)
        .px(12.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
}

fn toggle_selected(s: &mut State, id: &str) {
    let selected = &mut s.features.groups.mine.selected;
    if !selected.remove(id) {
        selected.insert(id.to_owned());
    }
}

/// The element a row's menu hangs from. The menu itself is built by
/// [`overlays`], outside the scrolling list.
fn anchor(key: &str, trigger: El) -> El {
    row().key(format!("{key}-trigger")).child(trigger)
}

fn rooms_of<'a>(s: &'a State, group_id: &'a str) -> impl Iterator<Item = &'a Room> {
    s.features.groups.mine.instances.iter().filter(move |room| room.group_id == group_id)
}

/// Rooms the menu lists; a large group's others are on its own page.
const ROOMS: usize = 8;

/// The open rooms of a group, the fullest first.
pub fn fullest<'a>(s: &'a State, group_id: &'a str) -> Vec<&'a Room> {
    let mut rooms: Vec<&Room> = rooms_of(s, group_id).collect();
    rooms.sort_by_key(|room| std::cmp::Reverse(room.people));
    rooms
}

/// The menu of the fullest rooms. Picking one shows the ways into it.
fn rooms_menu(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, group_id: &str) {
    let mut list = Menu::new(key.to_owned())
        .open(true)
        .max_width(380.0)
        .on_close(|s: &mut State| s.ui.open = None);
    let rooms = fullest(s, group_id);
    for room in rooms.iter().take(ROOMS) {
        let parsed = crate::location::parse_location(&room.location);
        let world = if room.world.is_empty() {
            match s.features.now.info.worlds.get(&parsed.world_id) {
                Some(crate::features::now::info::Lookup::Ready(world)) => world.name.clone(),
                _ => i18n::t("ui.groups.instance", "Instance"),
            }
        } else {
            room.world.clone()
        };
        let title = format!("{} #{}", crate::ui::one_line(&world), parsed.instance_name);
        let location = room.location.clone();
        let mut entry = item(&title, move |s, tx| crate::features::invites::launch(s, &location, tx)).key(room.location.clone());
        entry = match crate::ui::location_flag(k, &room.location) {
            Some(flag) => entry.lead(flag),
            None => entry.icon(&icons::GLOBE),
        };
        if room.people > 0 {
            entry = entry.shortcut(i18n::number(room.people));
        }
        list = list.item(entry);
    }
    if rooms.len() > ROOMS {
        let label = i18n::t("ui.groups.show_all", "Show all ({count})").replace("{count}", &rooms.len().to_string());
        let id = group_id.to_owned();
        list = list.separator().item(item(&label, move |s, tx| show_rooms(s, &id, tx)).icon(&icons::LIST));
    }
    let _ = list.build(k, layer);
}

/// Opens the group beside the list, on its rooms.
fn show_rooms(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(name) = s.features.groups.mine.groups.iter().find(|group| group.id == id).map(|group| group.title().to_owned()) else {
        return;
    };
    s.features.groupview.tab = crate::features::groupview::Tab::Instances;
    crate::shell::inspect(s, Entity::Group, id, &name, tx);
}

fn group_menu(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, group: &GroupRow) {
    let mut list = Menu::new(key.to_owned())
        .open(true)
        .on_close(|s: &mut State| s.ui.open = None);
    let target = group.clone();
    list = visibility_items(
        list.group_label(i18n::display("dialog.group.actions.visibility")),
        Some(group.visibility.as_str()),
        move |s, value| actions::set_visibility(s, vec![target.clone()], value),
    );
    let (represent_id, on) = (group.id.clone(), !group.representing);
    let represent = if on {
        i18n::t("ui.groups.represent", "Represent this group")
    } else {
        i18n::t("ui.groups.unrepresent", "Stop representing")
    };
    list = list.separator().item(item(&represent, move |s, _| actions::represent(s, &represent_id, on)).icon(&icons::BADGE_CHECK));
    if !group.owned_by(s.store.me()) {
        let target = group.clone();
        list = list.item(item(&i18n::display("view.my_groups.leave"), move |s, _| {
            actions::leave(s, vec![target.clone()]);
        }).icon(&icons::LOG_OUT));
    }
    let _ = list.build(k, layer);
}

/// The open row menu, if there is one.
pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(key) = s.ui.open.clone() else {
        return;
    };
    if let Some(id) = key.strip_prefix("rooms-") {
        rooms_menu(s, k, layer, &key, id);
    } else if let Some(id) = key.strip_prefix("mygroup-") {
        if let Some(group) = s.features.groups.mine.groups.iter().find(|group| group.id == id) {
            group_menu(s, k, layer, &key, group);
        }
    }
}

pub fn membership(s: &State, k: &Kit, group: &GroupRow, position: Option<usize>) -> El {
    let mine = &s.features.groups.mine;
    let owner = group.owned_by(s.store.me());
    let id = group.id.clone();
    let mut line = base(k, &format!("group-{id}"), group.title()).role("button");
    if mine.editing {
        let selected = mine.selected.contains(&id);
        let flip = id.clone();
        line = line.on_press(move |s: &mut State| toggle_selected(s, &flip)).checked(selected);
        let flip = id.clone();
        line = line.child(
            Checkbox::new(selected)
                .label(format!("{} {}", i18n::display("common.actions.select"), group.title()))
                .hide_label()
                .on_toggle(move |s: &mut State| toggle_selected(s, &flip))
                .build(k)
                .key(format!("select-{id}")),
        );
        if let Some(position) = position {
            line = line.child(mover(k, &id, position));
        }
        if mine.drag.as_ref().is_some_and(|(dragged, _)| *dragged == id) {
            line = line.fill(k.c.surface_raised);
        }
    } else {
        let key = format!("mygroup-{id}");
        line = line
            .on_press_tx(inspect(group))
            .on_secondary_press(move |s: &mut State, _, _| s.ui.toggle(&key));
    }
    line = line
        .child(picture(s, k, &group.icon_url, 32.0, 8.0, &icons::BOXES).key("picture"))
        .child(words(k, group.title(), &detail(group)).key("words"));
    if group.representing {
        line = line.child(mark(k, "representing", &icons::BADGE_CHECK, &i18n::display("dialog.group.members.representing"), k.c.icon_accent));
    }
    if owner {
        line = line.child(mark(k, "owner", &icons::USER_STAR, &i18n::display("dialog.group.label.owner_2"), k.c.warning.icon));
    }
    match group.visibility.as_str() {
        "friends" => line = line.child(mark(k, "visibility", &icons::USERS, &visibility_label("friends"), k.c.icon_faint)),
        "hidden" => line = line.child(mark(k, "visibility", &icons::EYE_OFF, &visibility_label("hidden"), k.c.icon_faint)),
        _ => {}
    }
    if mine.editing {
        return line;
    }
    let count = rooms_of(s, &id).count();
    if count > 0 {
        let key = format!("rooms-{id}");
        let name = key.clone();
        let label = i18n::t("ui.groups.open_count", "{count} open").replace("{count}", &count.to_string());
        let trigger = Button::new(label)
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| s.ui.toggle(&name))
            .build(k)
            .key(format!("{key}-button"));
        line = line.child(anchor(&key, trigger));
    }
    let key = format!("mygroup-{id}");
    let trigger = more(k, &key, &i18n::display("view.my_groups.row_actions"));
    line.child(anchor(&key, trigger))
}

/// An invitation, a request or a block, with its answers.
pub fn pending(s: &State, k: &Kit, group: &GroupRow, kind: Kind) -> El {
    // What someone came for is a button with its name; the ways to refuse are icons.
    type Refusal = (Answer, &'static str, &'static rune::Icon);
    let (main, others): ((Answer, &str), &[Refusal]) = match kind {
        Kind::Invited => (
            (Answer::Accept, "view.my_groups.accept_invite"),
            &[
                (Answer::Decline, "view.my_groups.decline_invite", &icons::X),
                (Answer::Block, "view.my_groups.block", &icons::BAN),
            ],
        ),
        Kind::Requested => ((Answer::Withdraw, "view.my_groups.cancel_request"), &[]),
        Kind::Blocked => ((Answer::Unblock, "view.my_groups.unblock"), &[]),
    };
    let prefix = kind.status();
    let id = &group.id;
    let status = i18n::display(&format!("dialog.group.values.membership.{prefix}"));
    // Beside three answers a phone has room for the size alone: the answers say what it is.
    let (status, about) = match group.member_count.filter(|_| crate::ui::phone()) {
        Some(count) => (
            String::new(),
            i18n::display_with(
                "host.tools_dialogs.group_moderation.member_count",
                &[("count", &count.to_string())],
            ),
        ),
        None => (status, detail(group)),
    };
    let facts = [status, about].into_iter().filter(|it| !it.is_empty()).collect::<Vec<_>>().join(" · ");
    let mut line = base(k, &format!("{prefix}-{id}"), group.title())
        .role("button")
        .on_press_tx(inspect(group))
        .child(picture(s, k, &group.icon_url, 32.0, 8.0, &icons::BOXES).key("picture"))
        .child(words(k, group.title(), &facts).key("words"));
    if s.features.groups.mine.busy_row == *id {
        return line.child(rune_kit::Spinner::new().build(k));
    }
    let target = group.clone();
    line = line.child(crate::ui::row_button(k, format!("{:?}-{id}", main.0), i18n::display(main.1), move |s, tx| {
        actions::answer(s, &target, main.0, tx);
    }));
    let icons = others.iter().map(|&(answer, label, picture)| {
        let target = group.clone();
        crate::ui::icon_button(k, format!("{answer:?}-{id}"), picture, &i18n::display(label), false, move |s, tx| {
            actions::answer(s, &target, answer, tx);
        })
    });
    line.child(row().key("refusals").items_center().children(icons))
}
