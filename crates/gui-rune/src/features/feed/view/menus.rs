//! The row's context menu and the view's options menu.

use rune::{El, PointerPress, Tx, el};
use rune_kit::{IconButton, Kit, Menu, MenuItem, context_menu};

use super::super::actions;
use super::super::control;
use super::super::details;
use super::super::layout::Col;
use super::super::kind::Kind as FeedKind;
use super::super::names;
use super::super::prefs::View;
use super::super::row::Row;
use super::{columns, table};
use crate::entitydialog::Kind;
use crate::features::invites;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::ui::icons;
use crate::{i18n, vrchatweburls};

#[derive(Debug, Clone)]
pub enum Target {
    Row { column: Option<String>, row_id: String },
    Header(Col),
}

/// Which context menu is open, and where.
#[derive(Debug, Clone)]
pub struct MenuAt {
    pub target: Target,
    pub at: PointerPress,
}

pub fn open_at(s: &mut State, column: Option<&str>, row_id: &str, at: PointerPress) {
    let target = Target::Row { column: column.map(str::to_owned), row_id: row_id.to_owned() };
    s.features.feed.menu = Some(MenuAt { target, at });
}

/// Opens the menu under the pointer that pressed a "More" button.
pub fn open_here(s: &mut State, column: Option<&str>, row_id: &str, tx: &mut Tx) {
    let at = tx
        .press_point()
        .map_or(PointerPress { x: 240.0, y: 160.0 }, |point| point.window());
    open_at(s, column, row_id, at);
}

fn close(s: &mut State) {
    s.features.feed.menu = None;
}

/// An entry that closes the menu before doing its work.
fn item(label: String, run: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        close(s);
        run(s, tx);
    })
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(menu) = &s.features.feed.menu else { return };
    let base = context_menu("feed-context", el(), Some(menu.at)).on_close(close);
    let built = match &menu.target {
        Target::Header(column) => Some(table::header_menu(s, base, *column)),
        Target::Row { column, row_id } => details::find(s, column.as_deref(), row_id)
            .map(|found| row_menu(s, base, &found, column.is_none())),
    };
    if let Some(built) = built {
        let trigger = built.build(k, layer);
        layer.push(trigger);
    }
}

fn row_menu(s: &State, mut menu: Menu, found: &Row, filters: bool) -> Menu {
    let id = found.user_id.clone();
    let name = names::of(s, found);
    if !id.is_empty() {
        let (user, title) = (id.clone(), name.clone());
        menu = menu.item(
            item(i18n::t("ui.feed.open_profile", "Open profile"), move |s, tx| {
                actions::open_person(s, &user, &title, tx);
            })
            .icon(&icons::USER),
        );
    }
    let location = found.shown_location().to_owned();
    let parsed = parse_location(&location);
    if !parsed.world_id.is_empty() {
        let (target, world) = (location.clone(), found.world_name.clone());
        menu = menu.item(
            item(i18n::t("ui.feed.open_world", "Open world"), move |s, tx| {
                actions::open_world(s, &target, &world, tx);
            })
            .icon(&icons::GLOBE),
        );
    }
    if parsed.group_id.is_some() {
        let (target, group) = (location.clone(), found.group_name.clone());
        menu = menu.item(
            item(i18n::t("ui.feed.open_group", "Open group"), move |s, tx| {
                actions::open_group(s, &target, &group, tx);
            })
            .icon(&icons::USERS_ROUND),
        );
    }
    if !parsed.world_id.is_empty() {
        menu = place_items(s, menu, found, &location);
    }
    let me = s.store.me() == id;
    if !id.is_empty() && !me {
        menu = person_items(s, menu.separator(), &id, &name);
    }
    if !name.is_empty() {
        let copied = name.clone();
        menu = menu.item(
            item(i18n::t("ui.feed.copy_name", "Copy display name"), move |s, tx| {
                let what = i18n::t("ui.feed.display_name", "Display name");
                actions::copy(s, &copied, &what, tx);
            })
            .icon(&icons::COPY),
        );
    }
    if filters {
        menu = filter_items(s, menu.separator(), found, &name, &parsed.world_id);
    }
    menu
}

fn place_items(s: &State, mut menu: Menu, found: &Row, location: &str) -> Menu {
    if is_real_instance(location) {
        let target = location.to_owned();
        menu = menu.item(item(
            i18n::t("ui.feed.launch", "Launch into this instance"),
            move |s, tx| invites::launch(s, &target, tx),
        ));
    }
    if actions::can_self_invite(s, location) {
        let target = location.to_owned();
        menu = menu.item(item(i18n::display("dialog.launch.self_invite"), move |s, tx| {
            actions::self_invite(s, &target, tx);
        }));
    }
    let (target, world) = (location.to_owned(), found.world_name.clone());
    menu = menu.item(item(i18n::display("dialog.world.actions.new_instance"), move |s, tx| {
        actions::open_world(s, &target, &world, tx);
    }));
    let world_id = parse_location(location).world_id;
    let title = if found.world_name.is_empty() { world_id.clone() } else { found.world_name.clone() };
    let id = world_id.clone();
    menu = menu.item(
        item(i18n::display("dialog.world.actions.show_previous_instances"), move |s, tx| {
            invites::previous_instances(s, Kind::World, &id, &title, tx);
        })
        .icon(&icons::HISTORY),
    );
    menu.item(
        item(i18n::t("ui.feed.copy_link", "Copy world link"), move |s, tx| {
            tx.copy(vrchatweburls::world_url(&world_id));
            s.ui.toasts.success(i18n::display("message.world.url_copied"));
        })
        .icon(&icons::LINK),
    )
}

fn person_items(s: &State, mut menu: Menu, id: &str, name: &str) -> Menu {
    // The person's menu acts on where they are now, not where the row was.
    if let Some(now) = actions::current_location(s, id) {
        let target = now.clone();
        menu = menu.item(item(
            i18n::t("ui.feed.join_now", "Launch to where they are"),
            move |s, tx| invites::launch(s, &target, tx),
        ));
        if actions::can_self_invite(s, &now) {
            menu = menu.item(item(
                i18n::t("ui.feed.invite_myself_there", "Invite myself to where they are"),
                move |s, tx| actions::self_invite(s, &now, tx),
            ));
        }
    }
    let (user, title) = (id.to_owned(), name.to_owned());
    menu = menu.item(
        item(i18n::display("view.feed.modal.invite"), move |s, _| {
            actions::ask_invite(s, &user, &title);
        })
        .icon(&icons::SEND)
        .disabled(actions::my_location(s).is_none()),
    );
    let (user, title) = (id.to_owned(), name.to_owned());
    menu = menu.item(item(i18n::t("ui.feed.request_invite", "Request invite"), move |s, tx| {
        invites::request_invite(s, &user, &title, false, tx);
    }));
    if actions::can_boop(s) {
        let (user, title) = (id.to_owned(), name.to_owned());
        menu = menu.item(item(i18n::t("ui.feed.boop", "Boop"), move |s, tx| {
            invites::boop(s, &user, &title, tx);
        }));
    }
    let hidden = actions::is_hidden(s, id);
    let key = match (hidden, s.features.feed.prefs.hide_all) {
        (false, false) => "view.feed.context.hide_user",
        (true, false) => "view.feed.context.unhide_user",
        (false, true) => "view.feed.context.hide_user_all",
        (true, true) => "view.feed.context.unhide_user_all",
    };
    let user = id.to_owned();
    menu.item(
        item(i18n::display(key), move |s, _| actions::toggle_hidden(s, &user))
            .icon(if hidden { &icons::EYE } else { &icons::EYE_OFF }),
    )
}

fn filter_label(key: &str, value: &str) -> String {
    let text = i18n::display_with(key, &[("value", value)]);
    format!("{}: {text}", i18n::display("table.filter_action.label"))
}

fn filter_items(s: &State, mut menu: Menu, found: &Row, name: &str, world_id: &str) -> Menu {
    let id = found.user_id.clone();
    let only_user = filter_label("table.filter_action.only_user", name);
    if !id.is_empty() {
        let user = id.clone();
        menu = menu.item(
            item(only_user, move |s, _| control::set_scope(s, vec![user.clone()]))
                .icon(&icons::FILTER),
        );
        let scoped = &s.features.feed.scoped;
        if !scoped.is_empty() && !scoped.contains(&id) {
            let label = filter_label("table.filter_action.add_user_to_scope", name);
            menu = menu.item(item(label, move |s, _| {
                let mut next = s.features.feed.scoped.clone();
                next.push(id.clone());
                control::set_scope(s, next);
            }));
        }
    } else if !name.is_empty() {
        let search = name.to_owned();
        menu = menu.item(item(only_user, move |s, _| control::commit_search(s, search.clone())));
    }
    if let Some(kind) = found.kind {
        let label = filter_label("table.filter_action.only_type", &kind.label());
        menu = menu.item(item(label, move |s, _| control::set_kinds(s, vec![kind])));
        let chosen = &s.features.feed.prefs.kinds;
        let rest: Vec<FeedKind> = FeedKind::ALL
            .into_iter()
            .filter(|other| *other != kind && (chosen.is_empty() || chosen.contains(other)))
            .collect();
        if !rest.is_empty() {
            let label = filter_label("table.filter_action.exclude_type", &kind.label());
            menu = menu.item(item(label, move |s, _| control::set_kinds(s, rest.clone())));
        }
    }
    if !world_id.is_empty() {
        let world = if found.world_name.is_empty() { world_id } else { &found.world_name };
        let label = filter_label("table.filter_action.only_world", world);
        let search = world_id.to_owned();
        menu = menu.item(item(label, move |s, _| control::commit_search(s, search.clone())));
    }
    menu
}

/// The options of the table or the columns, beside the view switch.
pub fn view_options(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let label = i18n::display("table.label.columns");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .label(label.clone())
        .help(label)
        .on_press(|s: &mut State| s.ui.toggle("feed-options"))
        .build(k)
        .key("feed-options-button");
    let menu = Menu::new("feed-options")
        .trigger(trigger)
        .open(s.ui.is_open("feed-options"))
        .on_close(|s: &mut State| s.ui.open = None);
    let menu = match s.features.feed.prefs.view {
        View::Sentences => return None,
        View::Table => table::options(s, menu),
        View::Columns => columns::options(s, menu),
    };
    Some(menu.build(k, layer))
}
