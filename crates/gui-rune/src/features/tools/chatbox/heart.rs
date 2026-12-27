//! The heart rate monitor, and the dialog naming its avatar parameters.

use rune::{ScrollSpec, El, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput};
use vrcx_0_application_game::heart_rate::HeartRateParameters;

use super::Chatbox;
use crate::i18n;
use crate::state::State;

pub const SLOTS: [&str; 4] = ["value", "beat", "connected", "percent"];

/// The open dialog.
#[derive(Debug, Clone, Default)]
pub struct Parameters {
    drafts: [TextEdit; 4],
    defaults: Option<HeartRateParameters>,
    saving: bool,
}

fn slice(s: &mut State) -> &mut Chatbox {
    &mut s.features.tools.chatbox
}

fn say(key: &str) -> String {
    i18n::display(&format!("view.tools.chatbox.heart_rate.{key}"))
}

fn joined(parameters: &HeartRateParameters) -> [TextEdit; 4] {
    [&parameters.value, &parameters.beat, &parameters.connected, &parameters.percent]
        .map(|names| TextEdit::new(names.join(", ")))
}

pub fn names(draft: &str) -> Vec<String> {
    draft.split(',').map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect()
}

pub fn load(s: &State) {
    s.backend.blocking(
        "app__heart_rate_status_get",
        |host| serde_json::to_value(host.heart_rate().refreshed_status()),
        |s, result, _tx| match result.map(serde_json::from_value) {
            Ok(Ok(status)) => slice(s).heart = Some(status),
            Ok(Err(error)) => tracing::warn!(%error, "could not read the heart rate status"),
            Err(error) => tracing::warn!(%error, "could not read the heart rate status"),
        },
    );
}

#[derive(Clone, Copy)]
pub enum Setting {
    Connected(bool),
    SendParameters(bool),
}

pub fn set(s: &mut State, setting: Setting) {
    slice(s).heart_pending = true;
    let name = match setting {
        Setting::Connected(_) => "app__heart_rate_connected_set",
        Setting::SendParameters(_) => "app__heart_rate_send_parameters_set",
    };
    s.backend.blocking(
        name,
        move |host| {
            let heart = host.heart_rate();
            let saved = match setting {
                Setting::Connected(on) => heart.set_connected(on),
                Setting::SendParameters(on) => heart.set_send_parameters(on),
            }
            .map_err(|error| error.to_string())?;
            serde_json::to_value(saved).map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            slice(s).heart_pending = false;
            match result.map(serde_json::from_value) {
                Ok(Ok(status)) => slice(s).heart = Some(status),
                Ok(Err(error)) => tracing::warn!(%error, "could not read the heart rate status"),
                Err(error) => {
                    s.ui.toasts.error(i18n::labelled(say("save_failed"), &error));
                }
            }
        },
    );
}

pub fn open(s: &mut State) {
    slice(s).parameters = Some(Parameters::default());
    s.backend.blocking(
        "app__heart_rate_parameters_get",
        |host| Ok::<_, String>(host.heart_rate().parameters_editor()),
        |s, result, _tx| match result {
            Ok(editor) => {
                if let Some(dialog) = slice(s).parameters.as_mut() {
                    dialog.drafts = joined(&editor.parameters);
                    dialog.defaults = Some(editor.defaults);
                }
            }
            Err(error) => {
                slice(s).parameters = None;
                s.ui.toasts.error(error);
            }
        },
    );
}

fn close(s: &mut State) {
    slice(s).parameters = None;
}

fn reset(s: &mut State) {
    if let Some(dialog) = slice(s).parameters.as_mut() {
        if let Some(defaults) = &dialog.defaults {
            dialog.drafts = joined(defaults);
        }
    }
}

fn save(s: &mut State) {
    let Some(dialog) = slice(s).parameters.as_mut() else { return };
    if dialog.defaults.is_none() || dialog.saving {
        return;
    }
    dialog.saving = true;
    let [value, beat, connected, percent] = dialog.drafts.each_ref().map(|edit| names(&edit.text));
    let parameters = HeartRateParameters { value, beat, connected, percent };
    s.backend.blocking(
        "app__heart_rate_parameters_set",
        move |host| host.heart_rate().set_parameters(parameters),
        |s, result, _tx| match result {
            Ok(_) => close(s),
            Err(error) => {
                if let Some(dialog) = slice(s).parameters.as_mut() {
                    dialog.saving = false;
                }
                s.ui.toasts.error(i18n::labelled(say("parameters.save_failed"), &error));
            }
        },
    );
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(dialog) = &s.features.tools.chatbox.parameters else { return };
    let ready = dialog.defaults.is_some() && !dialog.saving;
    let mut fields = col().key("heart-parameters").w_full().gap(10.0);
    for (index, slot) in SLOTS.iter().enumerate() {
        let name = say(&format!("parameters.{slot}"));
        let input = TextInput::new(&dialog.drafts[index])
            .label(name.clone())
            .width(None)
            .spellcheck(false)
            .on_edit(move |s: &mut State| -> &mut TextEdit {
                let chatbox = &mut s.features.tools.chatbox;
                &mut chatbox.parameters.get_or_insert_with(Parameters::default).drafts[index]
            })
            .build(k)
            .key(format!("heart-parameter-{slot}"))
            .w_full();
        fields = fields.child(
            col()
                .key(format!("heart-field-{slot}"))
                .w_full()
                .gap(3.0)
                .child(text(name).font(k.ty.ui).color(k.c.text_base))
                .child(input)
                .child(
                    text(say(&format!("parameters.{slot}_hint")))
                        .font(crate::ui::small_print(k))
                        .color(k.c.text_muted)
                        .wrap(),
                ),
        );
    }
    fields = fields.child(
        text(say("parameters.vrcosc")).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap(),
    );
    let button = |key: &str, label: &str, variant, enabled: bool, press: fn(&mut State)| {
        Button::new(i18n::display(label))
            .variant(variant)
            .disabled(!enabled)
            .on_press(press)
            .build(k)
            .key(key.to_owned())
    };
    let bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(button("heart-reset", "common.actions.reset", ButtonVariant::Neutral, ready, reset))
        .child(rune::spacer())
        .child(button("heart-cancel", "common.actions.cancel", ButtonVariant::Neutral, true, close))
        .child(button("heart-save", "common.actions.save", ButtonVariant::Contrast, ready, save));
    Dialog::new("chatbox-heart-parameters", say("parameters.title"))
        .open(true)
        .description(say("parameters.description"))
        .width(440.0)
        .fit()
        // The fields scroll when the window is too short for all of them.
        .child(
            col()
                .key("heart-scroll")
                .w_full()
                .shrink()
                .min_h(0.0)
                .px(16.0)
                .pt(2.0)
                .scroll(ScrollSpec::default())
                .child(fields),
        )
        .child(bar.px(16.0).py(12.0))
        .on_close(close)
        .build(k, layer);
}
