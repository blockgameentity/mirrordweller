//! The card frame, and the AFK and heart rate cards.

use rune::{El, TextEdit, col, icon, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, TextInput};
use vrcx_0_application_game::chatbox::CHATBOX_LIMITS;

use super::heart::{self, Setting};
use super::{edit, set_afk, Chatbox};
use crate::features::tools::common;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub(super) fn say(key: &str) -> String {
    i18n::display(&format!("view.tools.chatbox.{key}"))
}

pub(super) fn note(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()
}

fn surface(k: &Kit, key: &str) -> El {
    col().key(format!("chatbox-card-{key}")).w_full().radius(10.0).border(1.0, k.c.border_muted)
}

fn heading(k: &Kit, title: String) -> El {
    text(title).font(k.ty.body_medium).color(k.c.text_base)
}

/// A card that is always open, with controls at the right of its title.
pub(super) fn card(k: &Kit, key: &str, title: String, controls: Vec<El>, body: Vec<El>) -> El {
    let head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(heading(k, title).grow(1.0))
        .children(controls);
    surface(k, key).padding(12.0).gap(10.0).child(head).children(body)
}

/// A card that folds away. It is open while `on`, until the user says otherwise.
pub(super) fn fold(
    chatbox: &Chatbox,
    k: &Kit,
    key: &'static str,
    (title, description): (String, String),
    on: bool,
    action: El,
    body: impl FnOnce() -> Vec<El>,
) -> El {
    let open = chatbox.cards.get(key).copied().unwrap_or(on);
    let chevron = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let toggle = row()
        .key(format!("chatbox-fold-{key}"))
        .role("button")
        .label(title.clone())
        .grow(1.0)
        .min_w(0.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .on_press(move |s: &mut State| {
            s.features.tools.chatbox.cards.insert(key, !open);
        })
        .child(icon(chevron, 16.0).color(k.c.icon_muted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(heading(k, title))
                .child(text(description).font(k.ty.small).color(k.c.text_muted).truncate()),
        );
    let head = row().w_full().gap(8.0).items_center().child(toggle).child(action);
    let mut card = surface(k, key).padding(12.0).gap(10.0).child(head);
    if open {
        card = card.children(body());
    }
    card
}

fn switch_row(k: &Kit, key: &str, label: String, hint: Option<String>, on: bool, press: fn(&mut State, bool)) -> El {
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base).wrap().w_full())
        .children(hint.map(|hint| note(k, hint)));
    row()
        .key(format!("{key}-row"))
        .w_full()
        .gap(10.0)
        .items_center()
        .child(words)
        .child(common::switch(k, key, &label, on, move |s, _tx| press(s, !on)))
}

/// How much of a box's room is used.
pub(super) fn counter(k: &Kit, used: usize, max: usize) -> El {
    let color = if used >= max { k.c.danger.fg } else { k.c.text_faint };
    text(format!("{used} / {max}")).font(k.ty.small).color(color)
}

pub(super) fn afk(chatbox: &Chatbox, k: &Kit) -> El {
    let Some(config) = &chatbox.config else { return col() };
    let manual = chatbox.status.as_ref().is_some_and(|status| status.manual_afk);
    let vr = chatbox.status.as_ref().is_some_and(|status| status.vr_mode);
    let description = say(if manual { "afk.active" } else { "module_off" });
    let action = common::switch(k, "chatbox-go-afk", &say("afk.go_afk"), manual, move |s, _tx| {
        set_afk(s, !manual);
    });
    fold(chatbox, k, "afk", (say("afk.title"), description), false, action, || {
        let mut body = Vec::new();
        if let Some(draft) = chatbox.drafts.get("afk") {
            body.push(
                col()
                    .key("chatbox-afk-field")
                    .w_full()
                    .gap(3.0)
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .items_center()
                            .child(note(k, say("afk.text")).grow(1.0))
                            .child(counter(
                                k,
                                crate::chatbox::char_count(&draft.text),
                                CHATBOX_LIMITS.max_afk_text_chars as usize,
                            )),
                    )
                    .child(
                        TextInput::new(draft)
                            .label(say("afk.text"))
                            .placeholder(say("afk.text_placeholder"))
                            .width(None)
                            .on_edit(|s: &mut State| -> &mut TextEdit {
                                s.features.tools.chatbox.drafts.edit("afk")
                            })
                            .on_change(|s: &mut State, _tx| edit::cap_afk_text(s))
                            .on_blur(|s: &mut State, _| edit::commit_afk_text(s))
                            .on_submit(|s: &mut State, _| edit::commit_afk_text(s))
                            .build(k)
                            .key("chatbox-afk-text")
                            .w_full(),
                    ),
            );
        }
        body.push(switch_row(
            k,
            "chatbox-afk-duration",
            say("afk.show_duration"),
            None,
            config.afk.show_duration,
            |s, on| edit::update(s, |config| config.afk.show_duration = on),
        ));
        if vr {
            body.push(switch_row(
                k,
                "chatbox-afk-headset",
                say("afk.auto_headset"),
                Some(say("afk.auto_headset_hint")),
                config.afk.auto_when_headset_removed,
                |s, on| edit::update(s, |config| config.afk.auto_when_headset_removed = on),
            ));
        }
        body
    })
}

pub(super) fn heart_rate(chatbox: &Chatbox, k: &Kit) -> El {
    let status = chatbox.heart.as_ref();
    let active = status.is_some_and(|heart| heart.enabled);
    let pending = chatbox.heart_pending;
    let unavailable =
        status.is_some_and(|heart| heart.phase == "unavailable") && !active;
    let send = status.is_none_or(|heart| heart.send_parameters);
    let description = say(if active { "module_on" } else { "module_off" });
    let connect = say("heart_rate.connect");
    // With no Bluetooth there is nothing to switch; the card says so.
    let action = if unavailable {
        col()
    } else {
        common::switch(k, "chatbox-heart-connect", &connect, active, move |s, _tx| {
            if !pending {
                heart::set(s, Setting::Connected(!active));
            }
        })
    };
    fold(chatbox, k, "heart", (say("heart_rate.title"), description), active, action, || {
        let reading = status.and_then(|heart| heart.reading());
        let words = status.map_or_else(|| say("heart_rate.off"), |heart| heart.text());
        let tone = if reading.is_some() { k.c.text_base } else { k.c.text_muted };
        let mut now = row()
            .key("chatbox-heart-now")
            .w_full()
            .px(10.0)
            .py(10.0)
            .gap(10.0)
            .items_center()
            .radius(8.0)
            .fill(k.c.surface_raised)
            .child(icon(&icons::ACTIVITY, 16.0).color(tone))
            .child(text(words).font(k.ty.ui).color(tone).grow(1.0).wrap());
        if let Some(bpm) = reading {
            now = now
                .child(text(bpm.to_string()).font(rune::TextStyle::new(20.0, 600.0)).color(k.c.text_base))
                .child(text(say("heart_rate.bpm_unit")).font(k.ty.small).color(k.c.text_muted));
        }
        let label = say("heart_rate.send_parameters");
        let mut parameters = row()
            .key("chatbox-heart-send-row")
            .w_full()
            .gap(10.0)
            .items_center()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base))
                    .child(note(k, say("heart_rate.send_parameters_hint"))),
            );
        if send {
            let open = say("heart_rate.parameters.open");
            parameters = parameters.child(
                IconButton::new(&icons::SLIDERS_HORIZONTAL)
                    .variant(IconButtonVariant::GhostMuted)
                    .label(open.clone())
                    .help(open)
                    .on_press(heart::open)
                    .build(k)
                    .key("chatbox-heart-parameters-open"),
            );
        }
        parameters = parameters.child(common::switch(k, "chatbox-heart-send", &label, send, move |s, _tx| {
            if !pending {
                heart::set(s, Setting::SendParameters(!send));
            }
        }));
        let hint = i18n::display_with(
            "view.tools.chatbox.heart_rate.hint",
            &[("variable", "{heartrate}")],
        );
        vec![now, parameters, note(k, say("heart_rate.devices")), note(k, hint)]
    })
}
