//! The right-click menus: of a row, a visit, a person, a video or a heading.

use rune::{El, PointerPress, Tx, el};
use rune_kit::{Kit, Menu, MenuItem, context_menu};
use vrcx_0_contracts::game_log_query::GameLogRowOutput;

use super::super::layout::{self, Col};
use super::super::model::{self, Who};
use super::super::prefs::View;
use super::super::{actions, control, names};
use super::list;
use crate::features::{invites, worldview};
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::ui::table_layout::menu as columns_menu;
use crate::ui::icons;
use crate::i18n;

#[derive(Debug, Clone)]
pub enum Target {
    Row(Box<GameLogRowOutput>),
    Place { location: String, world_id: String, world_name: String, group_name: String },
    Person { user_id: String, name: String, kind: String },
    Video { link: String, copy: String },
    Friends(Vec<Who>),
    Header(Col),
}

const CONTEXT: &str = "sessions-context";

/// Which context menu is open, and where.
#[derive(Debug, Clone)]
pub struct MenuAt {
    pub target: Target,
    pub at: PointerPress,
}

pub fn open_at(s: &mut State, target: Target, at: PointerPress) {
    s.features.sessions.menu = Some(MenuAt { target, at });
    s.ui.open = Some(CONTEXT.to_owned());
}

/// Opens a menu under the pointer that pressed a button.
pub fn open_here(s: &mut State, target: Target, tx: &mut Tx) {
    let at = tx
        .press_point()
        .map_or(PointerPress { x: 240.0, y: 160.0 }, |point| point.window());
    open_at(s, target, at);
}

fn close(s: &mut State) {
    s.features.sessions.menu = None;
    s.ui.open = None;
}

/// An entry that closes the menu before doing its work.
fn item(label: String, run: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        close(s);
        run(s, tx);
    })
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(menu) = &s.features.sessions.menu else { return };
    if !s.ui.is_open(CONTEXT) {
        return;
    }
    let base = context_menu(CONTEXT, el(), Some(menu.at)).on_close(close);
    let built = match &menu.target {
        Target::Header(column) => header(s, base, *column),
        Target::Row(found) => row(s, k, base, found),
        Target::Place { location, world_id, world_name, group_name } => {
            let menu = place(s, base, location, world_id, world_name, group_name, None);
            world_filter(menu, world_id, world_name)
        }
        Target::Person { user_id, name, kind } => {
            let menu = person(base, user_id, name);
            filters(s, menu, user_id, name, kind)
        }
        Target::Video { link, copy } => video(s, base, link, copy),
        Target::Friends(friends) => friends.iter().fold(base, |menu, who| {
            let (id, name) = (who.user_id.clone(), who.name.clone());
            let shown = s.store.roster.friends.get(&id).map_or_else(|| name.clone(), |f| f.name.clone());
            menu.item(item(shown, move |s, tx| actions::open_person(s, &id, &name, tx)))
        }),
    };
    let trigger = built.build(k, layer);
    layer.push(trigger);
}

fn person(mut menu: Menu, user_id: &str, name: &str) -> Menu {
    if !user_id.is_empty() || !name.is_empty() {
        let (id, title) = (user_id.to_owned(), name.to_owned());
        menu = menu.item(
            item(i18n::display("view.charts.mutual_friend.actions.open_profile"), move |s, tx| {
                actions::open_person(s, &id, &title, tx);
            })
            .icon(&icons::USER),
        );
    }
    menu
}

/// What can be done with a world or one of its instances.
fn place(
    s: &State,
    mut menu: Menu,
    location: &str,
    world_id: &str,
    world_name: &str,
    group_name: &str,
    launch: Option<&Kit>,
) -> Menu {
    if world_id.is_empty() {
        return menu;
    }
    let (target, title) = (location.to_owned(), world_name.to_owned());
    let open = if location.is_empty() { world_id.to_owned() } else { target };
    menu = menu.item(
        item(i18n::display("common.actions.view_details"), move |s, tx| {
            actions::open_world(s, &open, &title, tx);
        })
        .icon(&icons::GLOBE),
    );
    if parse_location(location).group_id.is_some() {
        let (target, group) = (location.to_owned(), group_name.to_owned());
        menu = menu.item(
            item(i18n::t("ui.sessions.open_group", "Open group"), move |s, tx| {
                actions::open_group(s, &target, &group, tx);
            })
            .icon(&icons::USERS_ROUND),
        );
    }
    let target = world_id.to_owned();
    menu = menu.item(
        item(i18n::display("dialog.world.actions.share"), move |s, tx| {
            actions::copy_world_link(s, &target, tx);
        })
        .icon(&icons::SHARE2),
    );
    let (new, new_title) = (world_id.to_owned(), world_name.to_owned());
    menu = menu.separator().item(item(
        i18n::display("dialog.world.actions.new_instance"),
        move |s, tx| worldview::new_instance(s, &new, &new_title, false, tx),
    )
    .icon(&icons::FLAG));
    let (invited, invited_title) = (world_id.to_owned(), world_name.to_owned());
    let follow_up = if s.store.connection.game_running {
        "dialog.world.actions.new_instance_and_open_ingame"
    } else {
        "dialog.world.actions.new_instance_and_self_invite"
    };
    menu = menu.item(item(i18n::display(follow_up), move |s, tx| {
        worldview::new_instance(s, &invited, &invited_title, true, tx);
    }));
    let (id, title) = (world_id.to_owned(), world_name.to_owned());
    menu = menu.item(
        item(i18n::display("dialog.world.actions.show_previous_instances"), move |s, tx| {
            actions::instance_history(s, &id, &title, tx);
        })
        .icon(&icons::HISTORY),
    );
    let real = is_real_instance(location) && !parse_location(location).instance_id.is_empty();
    // React offers the launch entries on the table's rows, not on a visit.
    if let Some(k) = launch.filter(|_| real) {
        menu = menu.separator();
        for entry in invites::launch_menu(s, k, location) {
            menu = menu.item(entry);
        }
        let target = location.to_owned();
        menu = menu.separator().item(
            item(i18n::display("dialog.launch.self_invite"), move |s, tx| {
                actions::self_invite(s, &target, tx);
            })
            .disabled(!actions::can_self_invite(s, location))
            .icon(&icons::MESSAGE_SQUARE_TEXT),
        );
    }
    menu
}

fn filter_label(key: &str, value: &str) -> String {
    let text = i18n::display_with(key, &[("value", value)]);
    format!("{}: {text}", i18n::display("table.filter_action.label"))
}

fn world_filter(menu: Menu, world_id: &str, world_name: &str) -> Menu {
    if world_id.is_empty() {
        return menu;
    }
    let shown = if world_name.is_empty() { world_id } else { world_name };
    let search = world_id.to_owned();
    menu.separator().item(
        item(filter_label("table.filter_action.only_world", shown), move |s, _| {
            control::commit_search(s, search.clone());
        })
        .icon(&icons::FILTER),
    )
}

/// "Only this person", "only this type" and "hide this type".
fn filters(s: &State, mut menu: Menu, user_id: &str, name: &str, kind: &str) -> Menu {
    if !user_id.is_empty() {
        let shown = if name.is_empty() { user_id } else { name };
        let search = user_id.to_owned();
        menu = menu.separator().item(
            item(filter_label("table.filter_action.only_user", shown), move |s, _| {
                control::commit_search(s, search.clone());
            })
            .icon(&icons::FILTER),
        );
    }
    let prefs = &s.features.sessions.prefs;
    let offered = prefs.kinds_offered();
    let found = match prefs.view {
        View::Sessions => list::session_kind(kind),
        View::Table => offered.iter().copied().find(|it| *it == kind),
    };
    let Some(kind) = found else { return menu };
    let label = i18n::display(&format!("view.game_log.filters.{kind}"));
    menu = menu.item(item(filter_label("table.filter_action.only_type", &label), move |s, _| {
        control::set_kinds(s, vec![kind]);
    }));
    let chosen = &prefs.filter().kinds;
    let rest: Vec<&'static str> = offered
        .iter()
        .copied()
        .filter(|other| *other != kind && (chosen.is_empty() || chosen.contains(other)))
        .collect();
    if !rest.is_empty() {
        menu = menu.item(item(
            filter_label("table.filter_action.exclude_type", &label),
            move |s, _| control::set_kinds(s, rest.clone()),
        ));
    }
    menu
}

fn video(s: &State, mut menu: Menu, link: &str, copy: &str) -> Menu {
    if !link.is_empty() {
        let url = link.to_owned();
        menu = menu.item(
            item(i18n::display("common.actions.open_link"), move |s, tx| {
                actions::open_link(s, &url, tx);
            })
            .icon(&icons::EXTERNAL_LINK),
        );
    }
    let text = copy.to_owned();
    menu = menu.item(
        item(i18n::display("common.actions.copy"), move |s, tx| {
            actions::copy(s, text.clone(), tx);
        })
        .icon(&icons::COPY),
    );
    filters(s, menu, "", "", "VideoPlay")
}

fn row(s: &State, k: &Kit, mut menu: Menu, found: &GameLogRowOutput) -> Menu {
    let field = |value: &Option<String>| value.clone().unwrap_or_default().trim().to_owned();
    let (user, name, group) =
        (field(&found.user_id), field(&found.display_name), field(&found.group_name));
    let kind = found.r#type.as_str();
    let placed = matches!(kind, "Location" | "PortalSpawn");
    let world_id = model::world_id(found);
    let world = names::world(s, &field(&found.world_name), &world_id);
    if placed {
        let location = model::world_target(found);
        menu = place(s, menu, &location, &world_id, &world, &group, Some(k));
    }
    menu = person(menu, &user, &name);
    let link = model::external_link(found);
    if !link.is_empty() {
        menu = menu.item(
            item(i18n::display("view.game_log.action.open_link"), move |s, tx| {
                actions::open_link(s, &link, tx);
            })
            .icon(&icons::EXTERNAL_LINK),
        );
    }
    let copied = model::copy_text(found);
    if !copied.is_empty() {
        menu = menu.item(
            item(i18n::display("view.game_log.action.copy_detail"), move |s, tx| {
                actions::copy(s, copied.clone(), tx);
            })
            .icon(&icons::COPY),
        );
    }
    if model::can_delete(found) {
        let row = found.clone();
        menu = menu.item(
            item(i18n::display("common.actions.delete"), move |s, _| {
                actions::ask_delete(s, &row);
            })
            .icon(&icons::TRASH2),
        );
    }
    menu = filters(s, menu, &user, &name, kind);
    if placed {
        menu = world_filter(menu, &world_id, &world);
    }
    menu
}

fn header(s: &State, menu: Menu, column: Col) -> Menu {
    columns_menu::header(layout::Menu, s, menu, column.id())
}
