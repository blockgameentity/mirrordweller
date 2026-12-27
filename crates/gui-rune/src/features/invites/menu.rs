//! "Open in game, VR or desktop" for the context menu of an instance, and joining
//! one from outside the launch dialog.

use rune::Tx;
use rune_kit::{Kit, MenuItem};
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use crate::i18n;
use crate::location::is_real_instance;
use crate::state::State;
use crate::ui::icons;

use super::{closed, common, launch};

fn short_name(tag: &str) -> String {
    common::concrete(tag).map(|parsed| parsed.short_name).unwrap_or_default()
}

/// Asks the running game to go to `tag`.
fn open_in_game(s: &mut State, tag: String, mode: InstanceLaunchMode) {
    s.backend.call(
        "app__vrchat_instance_join",
        move |host| async move {
            let input = InstanceLaunchInput {
                location: launch::launch_location(&tag),
                short_name: short_name(&tag),
                mode,
            };
            host.instance_launch().join(input).await.map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(InstanceLaunchOutcome::Opened) => s.ui.toasts.success(i18n::display(
                "dialog.instance.success.vrchat_launch_request_sent",
            )),
            Ok(InstanceLaunchOutcome::SelfInvited) => {
                s.ui.toasts.success(i18n::display("message.invite.self_sent"));
            }
            Ok(InstanceLaunchOutcome::Failed { reason }) => {
                let title = i18n::display(
                    "dialog.instance.error.unable_to_open_this_instance_in_vrchat",
                );
                s.ui.toasts.error(format!("{title} {reason}"));
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Starts VRChat in `tag`.
fn start_game(s: &mut State, tag: String, desktop: bool) {
    s.backend.call(
        "app__start_game",
        move |host| async move {
            let location = launch::launch_location(&tag);
            launch::start(&host, &location, &short_name(&tag), desktop).await
        },
        |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(i18n::display("common.label.vrchat_launched")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Goes to `tag` in one step when the game runs, else offers how to start it.
pub(crate) fn join(s: &mut State, tag: &str, tx: &mut Tx) {
    let running =
        s.backend.host().map_or(s.store.connection.game_running, |host| host.is_game_running());
    if running {
        open_in_game(s, tag.to_owned(), InstanceLaunchMode::Auto);
    } else {
        launch::open(s, tag, launch::Given::default(), tx);
    }
}

/// The entries "Open in game", "Start in VR" and "Start on desktop" for a context menu of `location`.
/// Picking one closes `s.ui.open`; a menu kept elsewhere uses [`launch_menu_closing`].
pub fn launch_menu(s: &State, k: &Kit, location: &str) -> Vec<MenuItem> {
    launch_menu_closing(s, k, location, |s| s.ui.open = None)
}

/// [`launch_menu`] for a menu that `close` shuts.
pub fn launch_menu_closing(
    s: &State,
    _k: &Kit,
    location: &str,
    close: fn(&mut State),
) -> Vec<MenuItem> {
    let usable = is_real_instance(location);
    let open = usable && !closed::is_closed(s, location);
    let entry = |label: String, glyph: &'static rune::Icon, enabled: bool| {
        MenuItem::new(label).icon(glyph).disabled(!enabled)
    };
    let (game, vr, desktop) = (location.to_owned(), location.to_owned(), location.to_owned());
    vec![
        entry(i18n::display("dialog.instance.action.open_in_game"), &icons::GAMEPAD2, open).on_select(
            move |s: &mut State| {
                close(s);
                open_in_game(s, game.clone(), InstanceLaunchMode::OpenOnly);
            },
        ),
        entry(i18n::t("ui.invites.start_vr", "Start in VR"), &icons::BOX, usable).on_select(move |s: &mut State| {
            close(s);
            start_game(s, vr.clone(), false);
        }),
        entry(i18n::t("ui.invites.start_desktop", "Start on desktop"), &icons::MONITOR, usable).on_select(
            move |s: &mut State| {
                close(s);
                start_game(s, desktop.clone(), true);
            },
        ),
    ]
}
