//! Changing one preference, with whatever else the change has to do.

use rune::Tx;

use super::{autostart, custom, hydrate};
use super::save::{save, save_then};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// Writes `value` under `name` by the same route React takes.
pub fn set(s: &mut State, name: &'static str, value: String, _tx: &mut Tx) {
    match name {
        "gameLogDisabled" if s.store.connection.game_running => {
            s.ui.toasts.error(i18n::display("message.gamelog.vrchat_must_be_closed"));
        }
        "gameLogDisabled" if value == "true" => ask(s, name, "confirm.disable_gamelog"),
        "feedPersistenceDisabled" if value == "true" => {
            ask(s, name, "confirm.disable_feed_persistence");
        }
        _ => apply(s, name, value),
    }
}

/// Turns something off only after saying what that loses.
fn ask(s: &mut State, name: &'static str, detail: &str) {
    s.ui.confirm = Some(Confirm::new(
        i18n::display("confirm.title"),
        i18n::display(detail),
        i18n::display("dialog.alertdialog.confirm"),
        move |s: &mut State, _tx| apply(s, name, "true".to_owned()),
    ));
}

fn apply(s: &mut State, name: &'static str, value: String) {
    let on = value == "true";
    match name {
        "StartAtWindowsStartup" => autostart::set(s, on),
        "cropInstancePrints" if on => {
            save_then(s, vec![(name.to_owned(), value)], |s, _tx| {
                custom::media::ask_crop_existing(s);
            });
        }
        "gameLogDisabled" => command(s, name, value, "appGameLogPersistenceSetDisabled", move |host| {
            host.set_game_log_persistence_disabled(on).map_err(|error| error.to_string())
        }),
        "feedPersistenceDisabled" => {
            if on {
                crate::features::feed::forget_live(s);
            }
            command(s, name, value, "appFeedPersistenceSetDisabled", move |host| {
                host.local_data()
                    .set_feed_persistence_disabled(on)
                    .map_err(|error| error.to_string())
            });
        }
        "wristOverlayEnabled" => command(s, name, value, "appVrOverlayEnabledSet", move |host| {
            host.set_vr_overlay_enabled(on).map(drop).map_err(|error| error.to_string())
        }),
        "discordActive" if on => discord_enable(s),
        key if key.starts_with("discord") => {
            save_then(s, vec![(key.to_owned(), value)], |s, _tx| reconcile(s));
        }
        "VRCX_ProxyEnabled" | "VRCX_SystemWindowFrame" => {
            save_then(s, vec![(name.to_owned(), value)], |s, _tx| {
                restart_pending(s);
            });
        }
        "notificationTTS" => tts_mode(s, value),
        "appLanguage" => language(s, value),
        _ => save(s, name, value),
    }
}

/// Goes through a host command that stores the value itself.
fn command(
    s: &mut State,
    name: &'static str,
    value: String,
    call: &'static str,
    run: impl FnOnce(&crate::backend::Host) -> Result<(), String> + Send + 'static,
) {
    let previous = s.features.settings.prefs.put(name, value);
    hydrate::apply(s);
    s.backend.blocking(call, run, move |s, result, _tx| {
        if let Err(error) = result {
            s.features.settings.prefs.restore(name, previous);
            hydrate::apply(s);
            s.ui.toasts.error(error);
        }
    });
}

fn discord_enable(s: &mut State) {
    s.backend.blocking(
        "appDisableVrchatRichPresence",
        |_host| {
            vrcx_0_host_desktop::shell_actions::disable_vrchat_rich_presence()
                .map(drop)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(()) => save_then(
                s,
                vec![("discordActive".to_owned(), "true".to_owned())],
                |s, _tx| reconcile(s),
            ),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn reconcile(s: &mut State) {
    s.backend.blocking(
        "appRuntimeDiscordReconcileRequest",
        |host| Ok::<_, String>(host.request_discord_reconcile()),
        |_, _, _| {},
    );
}

/// Marks that a change waits for a restart, and says so.
pub fn restart_pending(s: &mut State) {
    s.features.settings.restart_pending = true;
    s.ui.toasts.info(i18n::display("prompt.proxy_settings.saved_restart_required"));
}

fn language(s: &mut State, value: String) {
    save_then(s, vec![("appLanguage".to_owned(), value)], |s, tx| {
        custom::fonts::apply(s, tx);
        s.ui.toasts.success(i18n::display("common.settings_saved"));
    });
}

/// Says so aloud when speech is switched on, and stops it when switched off.
fn tts_mode(s: &mut State, value: String) {
    let prefs = &s.features.settings.prefs;
    let was_off = prefs.str("notificationTTS") == "Never";
    let voice = prefs.str("notificationTTSVoiceNative");
    if value == "Never" {
        custom::notify::speak(s, String::new(), voice);
    } else if was_off {
        let line = i18n::display(
            "view.settings.notifications.notifications.text_to_speech.tts_enabled_preview",
        );
        custom::notify::speak(s, line, voice);
    }
    save(s, "notificationTTS", value);
}

/// Back to what the key means while nothing is stored.
pub fn reset(s: &mut State, name: &'static str, tx: &mut Tx) {
    set(s, name, super::prefs::default_of(name).to_owned(), tx);
    super::text::sync(s);
}
