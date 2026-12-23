//! The right-click menu of a world or instance named in a widget.

use rune::{El, PointerPress, Tx, el};
use rune_kit::{Kit, MenuItem, context_menu};

use crate::entitydialog::Kind;
use crate::features::{invites, worldview};
use crate::i18n;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::ui::icons;
use crate::vrchatweburls::{LaunchUrl, launch_url, world_url};

const CONTEXT: &str = "dashboard-place";

#[derive(Debug, Clone)]
pub struct Place {
    pub location: String,
    pub world_name: String,
}

#[derive(Debug, Clone)]
pub struct Menu {
    place: Place,
    at: PointerPress,
}

/// Makes `target` open the menu for `place`, when it names a world.
pub fn menu_on(target: El, place: Place) -> El {
    if parse_location(&place.location).world_id.is_empty() {
        return target;
    }
    target.on_secondary_press(move |s: &mut State, at, _| {
        s.features.dashboard.place = Some(Menu { place: place.clone(), at });
        s.ui.open = Some(CONTEXT.to_owned());
    })
}

fn close(s: &mut State) {
    s.features.dashboard.place = None;
    s.ui.open = None;
}

/// An entry that closes the menu before doing its work.
fn item(key: &str, glyph: &'static rune::Icon, run: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(i18n::display(key)).icon(glyph).on_select_tx(move |s: &mut State, tx| {
        close(s);
        run(s, tx);
    })
}

fn share(s: &mut State, location: &str, tx: &mut Tx) {
    let parsed = parse_location(location);
    let url = if parsed.instance_id.is_empty() {
        world_url(&parsed.world_id)
    } else {
        launch_url(LaunchUrl {
            world_id: &parsed.world_id,
            instance_id: &parsed.instance_id,
            short_name: &parsed.short_name,
        })
    };
    tx.copy(url);
    s.ui.toasts.success(i18n::display("dialog.world.success.instance_url_copied"));
}

fn entries(s: &State, k: &Kit, place: &Place) -> Vec<MenuItem> {
    let world = parse_location(&place.location).world_id;
    let name = place.world_name.clone();
    let (id, title) = (world.clone(), name.clone());
    let location = place.location.clone();
    let mut out = vec![
        item("common.actions.view_details", &icons::GLOBE, move |s, tx| {
            crate::shell::inspect(s, Kind::World, &id, &title, tx);
        }),
        item("dialog.world.actions.share", &icons::SHARE2, move |s, tx| share(s, &location, tx)),
    ];
    let (id, title) = (world.clone(), name.clone());
    out.push(item("dialog.world.actions.new_instance", &icons::FLAG, move |s, tx| {
        worldview::new_instance(s, &id, &title, false, tx);
    }));
    let follow_up = if s.store.connection.game_running {
        "dialog.world.actions.new_instance_and_open_ingame"
    } else {
        "dialog.world.actions.new_instance_and_self_invite"
    };
    let (id, title) = (world.clone(), name.clone());
    out.push(item(follow_up, &icons::MAIL, move |s, tx| {
        worldview::new_instance(s, &id, &title, true, tx);
    }));
    out.push(item("dialog.world.actions.show_previous_instances", &icons::HISTORY, move |s, tx| {
        let title = if name.is_empty() { &world } else { &name };
        invites::previous_instances(s, Kind::World, &world, title, tx);
    }));
    let parsed = parse_location(&place.location);
    if is_real_instance(&place.location) && !parsed.instance_id.is_empty() {
        out.extend(invites::launch_menu(s, k, &place.location));
        let location = place.location.clone();
        out.push(item("dialog.launch.self_invite", &icons::MESSAGE_SQUARE_TEXT, move |s, tx| {
            let me = s.store.me().to_owned();
            invites::invite_to_instance(s, &location, vec![me], tx);
        }));
    }
    out
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(menu) = &s.features.dashboard.place else { return };
    if !s.ui.is_open(CONTEXT) {
        return;
    }
    let mut built = context_menu(CONTEXT, el(), Some(menu.at)).on_close(close);
    for entry in entries(s, k, &menu.place) {
        built = built.item(entry);
    }
    let trigger = built.build(k, layer);
    layer.push(trigger);
}
