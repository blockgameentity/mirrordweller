//! Text to speech, the notification filter buttons and the VR test switch.

use rune::{El, TextEdit, Tx};
use rune_kit::{Kit, TextInput};

use super::filters::{self, Surface};
use crate::features::settings::{change, rows};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

const VOICE: &str = "notificationTTSVoiceNative";

#[derive(Debug, Clone, Default)]
pub struct Data {
    /// `(id, name)` of the installed voices.
    pub voices: Vec<(String, String)>,
    /// The voices were asked for and there are none, so nothing can be read out.
    pub mute: bool,
    pub test: TextEdit,
    pub test_mode: bool,
}

pub fn load(s: &mut State) {
    s.backend.blocking(
        "appHostTtsVoices",
        |host| {
            Ok::<_, String>(
                host.tts_engine().voices().into_iter().map(|v| (v.id, v.name)).collect::<Vec<_>>(),
            )
        },
        |s, result, _tx| {
            let voices = result.unwrap_or_default();
            let stored = s.features.settings.prefs.str(VOICE);
            // A voice that was uninstalled would fail silently: go back to the default.
            if !voices.is_empty() && !stored.is_empty() && !voices.iter().any(|(id, _)| *id == stored)
            {
                crate::features::settings::save::save(s, VOICE, "");
            }
            s.features.settings.custom.notify.mute = voices.is_empty();
            s.features.settings.custom.notify.voices = voices;
        },
    );
}

pub fn speak(s: &mut State, text: String, voice: String) {
    let volume = s.features.settings.prefs.int("notificationTTSVolume").clamp(0, 100) as u8;
    s.backend.blocking(
        "appHostTtsSpeak",
        move |host| {
            let voice = (!voice.is_empty()).then_some(voice);
            host.tts_engine()
                .speak(&text, voice.as_deref(), volume)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            if result.is_err() {
                s.ui.toasts.error(i18n::display(
                    "view.settings.notifications.notifications.text_to_speech.tts_test_failed",
                ));
            }
        },
    );
}

fn test_line() -> String {
    i18n::t("ui.settings.tts_sample", "This is how your notifications sound.")
}

fn play(s: &mut State, _tx: &mut Tx) {
    let typed = s.features.settings.custom.notify.test.text.trim().to_owned();
    let line = if typed.is_empty() { test_line() } else { typed };
    let voice = s.features.settings.prefs.str(VOICE);
    speak(s, line, voice);
}

fn configure(k: &Kit, id: &str, surface: Surface) -> El {
    rows::button(k, id, &i18n::display("common.actions.configure"), move |s, _tx| {
        filters::open(s, surface);
    })
}

#[must_use]
pub fn row(s: &State, k: &Kit, layer: &mut Vec<El>, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let button = format!("open:{}", entry.id);
    let control = match entry.id {
        "notifications.desktop.filters" => configure(k, &button, Surface::Desktop),
        "notifications.desktop_widget.filters" => configure(k, &button, Surface::Widget),
        "notifications.tts.filters" => configure(k, &button, Surface::Tts),
        "notifications.tts.voice" => voice(s, k, layer, &label),
        "notifications.tts.test" => {
            let field = TextInput::new(&s.features.settings.custom.notify.test)
                .label(label.clone())
                .placeholder(test_line())
                .width(Some(260.0))
                .on_edit(|s: &mut State| &mut s.features.settings.custom.notify.test)
                .on_submit(play)
                .build(k)
                .key("tts-test");
            let play = rows::button(
                k,
                "tts-play",
                &i18n::display("view.settings.notifications.notifications.text_to_speech.play"),
                play,
            );
            rows::controls([field, play])
        }
        "notifications.test.send" => rows::button(
            k,
            "test-notification",
            &i18n::display("view.settings.notifications.notifications.test_notification.button"),
            send_test,
        ),
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn send_test(s: &mut State, _tx: &mut Tx) {
    let message =
        i18n::display("view.settings.notifications.notifications.test_notification.message");
    s.backend.blocking(
        "appNotificationTestSend",
        move |host| {
            host.send_test_notification(&message);
            Ok::<_, String>(())
        },
        |_, _, _| {},
    );
}

fn voice(s: &State, k: &Kit, layer: &mut Vec<El>, label: &str) -> El {
    let default = i18n::t(
        "view.settings.notifications.notifications.text_to_speech.system_default_voice",
        "System default",
    );
    let mut items = vec![(String::new(), default)];
    items.extend(s.features.settings.custom.notify.voices.iter().cloned());
    if items.len() == 1 {
        return rows::note(
            k,
            &i18n::display("view.settings.empty.no_text_to_speech_voices_are_available"),
        );
    }
    let current = s.features.settings.prefs.str(VOICE);
    rows::select(k, s, layer, "tts-voice", label, items, &current, |s, id, tx| {
        change::set(s, VOICE, id.clone(), tx);
        let preview = i18n::display(
            "view.settings.notifications.notifications.text_to_speech.tts_voice_preview",
        );
        speak(s, preview, id);
    })
}

#[must_use]
pub fn vr_row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let mut detail = entry.description_key.map(i18n::display);
    let button = format!("open:{}", entry.id);
    let control = match entry.id {
        "vr.notifications.filters" => configure(k, &button, Surface::Vr),
        "vr.hmd.filters" => configure(k, &button, Surface::Hmd),
        "vr.wrist.notifications" => configure(k, &button, Surface::Wrist),
        "vr.test.force-display" => {
            let on = s.features.settings.custom.notify.test_mode;
            if !on && !s.store.connection.steamvr_running {
                detail = Some(i18n::display("view.settings.vr.test_mode.requires_steamvr"));
                rows::note(k, &i18n::t("ui.settings.steamvr_off", "SteamVR is not running"))
            } else {
                rows::switch(k, "switch:vr-test", &label, on, |s, value, _tx| set_test_mode(s, value))
            }
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn set_test_mode(s: &mut State, on: bool) {
    s.features.settings.custom.notify.test_mode = on;
    s.backend.blocking(
        "appVrOverlayTestModeSet",
        move |host| {
            host.set_vr_overlay_test_mode(on)
                .map(|snapshot| snapshot.test_mode)
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| match result {
            Ok(applied) => s.features.settings.custom.notify.test_mode = applied,
            Err(error) => {
                s.features.settings.custom.notify.test_mode = !on;
                s.ui.toasts.error(error);
            }
        },
    );
}
