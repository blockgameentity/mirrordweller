//! The message box, translation and quick phrases.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Popover, Select,
    SelectAppearance, TextArea,
};
use vrcx_0_application_game::chatbox::CHATBOX_LIMITS;

use super::composer::{self, Busy};
use super::view_cards::{card, counter, note, say};
use super::{edit, model, Chatbox};
use crate::features::tools::common;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const OPTIONS: &str = "chatbox-message-options";
const TARGET: &str = "chatbox-translate-target";

fn word(key: &str) -> String {
    say(&format!("composer.{key}"))
}

fn open_translation_settings(s: &mut State, tx: &mut rune::Tx) {
    s.ui.open = None;
    crate::features::settings::jump(s, "integrations.translation.enabled", tx);
}

fn small(label: String, variant: ButtonVariant) -> Button {
    Button::new(label).variant(variant).control_size(ControlSize::Small)
}

fn options(s: &State, chatbox: &Chatbox, k: &Kit, layer: &mut Vec<El>) -> El {
    let open = s.ui.is_open(OPTIONS);
    let label = word("options");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(|s: &mut State| s.ui.toggle(OPTIONS))
        .build(k)
        .key(OPTIONS);
    let mut popover = Popover::new(OPTIONS)
        .label(label.clone())
        .title(label)
        .trigger(trigger)
        .open(open)
        .padding(12.0)
        .on_close(|s: &mut State| s.ui.open = None);
    let Some(config) = chatbox.config.as_ref().filter(|_| open) else {
        return popover.build(k, layer);
    };
    let option = |key: &str, label: String, on: bool, press: fn(&mut State, bool)| {
        row()
            .key(format!("{key}-row"))
            .w_full()
            .gap(10.0)
            .items_center()
            .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base).grow(1.0).wrap())
            .child(common::switch(k, key, &label, on, move |s, _tx| press(s, !on)))
    };
    let mut body = col()
        .key("chatbox-options-body")
        .w(300.0)
        .gap(10.0)
        .child(option(
            "chatbox-typing-indicator",
            say("settings.typing_indicator"),
            config.messages.typing_indicator,
            |s, on| edit::update(s, |config| config.messages.typing_indicator = on),
        ))
        .child(option(
            "chatbox-notify-sound",
            say("settings.notify_sound"),
            config.messages.notify_sound,
            |s, on| edit::update(s, |config| config.messages.notify_sound = on),
        ));
    if chatbox.composer.translation_enabled {
        body = body.child(
            small(word("translation_settings"), ButtonVariant::Neutral)
                .on_press_tx(open_translation_settings)
                .build(k)
                .key("chatbox-translation-settings"),
        );
    }
    popover = popover.child(body);
    popover.build(k, layer)
}

fn translation_controls(s: &State, chatbox: &Chatbox, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let composer = &chatbox.composer;
    if !composer.translation_enabled {
        return vec![
            small(word("set_up_translation"), ButtonVariant::Neutral)
                .on_press_tx(open_translation_settings)
                .build(k)
                .key("chatbox-set-up-translation"),
        ];
    }
    let on = composer.translate_on;
    let names: Vec<&str> = i18n::LANGUAGES.iter().map(|(_, name)| *name).collect();
    let current = i18n::LANGUAGES
        .iter()
        .find(|(code, _)| *code == composer.target())
        .map(|(_, name)| *name);
    let select = Select::new(TARGET, &names)
        .label(word("translation"))
        .appearance(SelectAppearance::Field)
        .width(150.0)
        .current(current)
        .open(s.ui.is_open(TARGET))
        .on_toggle(|s: &mut State| s.ui.toggle(TARGET))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(|s: &mut State, name: &str, _tx| {
            s.ui.open = None;
            if let Some((code, _)) = i18n::LANGUAGES.iter().find(|(_, it)| *it == name) {
                composer::set_target(s, code);
            }
        })
        .build(k, layer);
    vec![
        text(word("translate_to")).font(k.ty.small).color(k.c.text_muted),
        common::switch(k, "chatbox-translate-on", &word("translate_to"), on, move |s, _tx| {
            composer::set_translate_on(s, !on);
        }),
        select,
    ]
}

fn phrases(chatbox: &Chatbox, k: &Kit, can_save: bool) -> Option<El> {
    let quick = &chatbox.config.as_ref()?.messages.quick_phrases;
    if quick.is_empty() && !can_save {
        return None;
    }
    let mut line = row().key("chatbox-phrases").w_full().gap(6.0).flex_wrap().items_center();
    for (index, phrase) in quick.iter().enumerate() {
        let (sent, removed) = (phrase.clone(), phrase.clone());
        let remove = word("remove_phrase");
        line = line.child(
            row()
                .key(format!("chatbox-phrase-{index}"))
                .items_center()
                .radius(6.0)
                .fill(k.c.surface_raised)
                .child(
                    small(phrase.clone(), ButtonVariant::Neutral)
                        .help(word("send_phrase"))
                        .on_press_tx(move |s: &mut State, tx| {
                            composer::send(s, sent.clone(), sent.clone(), tx);
                        })
                        .build(k)
                        .key("send"),
                )
                .child(
                    IconButton::new(&icons::X)
                        .variant(IconButtonVariant::GhostMuted)
                        .label(remove.clone())
                        .help(remove)
                        .on_press(move |s: &mut State| composer::remove_phrase(s, &removed))
                        .build(k)
                        .key("remove"),
                ),
        );
    }
    if can_save {
        line = line.child(
            small(word("save_phrase"), ButtonVariant::Neutral)
                .icon(&icons::PLUS)
                .on_press(composer::save_phrase)
                .build(k)
                .key("chatbox-save-phrase"),
        );
    }
    Some(line)
}

fn translation(chatbox: &Chatbox, k: &Kit) -> Option<El> {
    let composer = &chatbox.composer;
    if composer.busy == Some(Busy::Translate) {
        return Some(note(k, word("translating")));
    }
    let translation = composer.translation.as_ref()?;
    let max = CHATBOX_LIMITS.max_chars as usize;
    let count = crate::chatbox::char_count(&translation.text);
    let long = count > max;
    let tone = if long { k.c.danger.fg } else { k.c.text_muted };
    let head = row()
        .w_full()
        .gap(8.0)
        .child(text(word("translated")).font(k.ty.small).color(k.c.text_muted).grow(1.0))
        .child(text(format!("{count} / {max}")).font(k.ty.small).color(tone));
    let mut block = col()
        .key("chatbox-translation")
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(8.0)
        .fill(k.c.surface_raised)
        .child(head)
        .child(text(translation.text.clone()).font(k.ty.ui).color(k.c.text_base).wrap().w_full());
    if long {
        let mut words = i18n::display_with(
            "view.tools.chatbox.composer.too_long",
            &[("max", &max.to_string())],
        );
        if !translation.llm {
            words = format!("{words} {}", word("shorten_needs_llm"));
        }
        block = block.child(text(words).font(k.ty.small).color(k.c.danger.fg).wrap().w_full());
    }
    let busy = composer.busy.is_some();
    let mut bar = row().w_full().gap(6.0).items_center().child(rune::spacer());
    if long && translation.llm {
        bar = bar.child(
            small(word("shorten"), ButtonVariant::Neutral)
                .disabled(busy)
                .on_press(composer::shorten)
                .build(k)
                .key("chatbox-shorten"),
        );
    } else if long {
        bar = bar.child(
            small(word("translation_settings"), ButtonVariant::Neutral)
                .on_press_tx(open_translation_settings)
                .build(k)
                .key("chatbox-long-settings"),
        );
    }
    let (message, source) = (translation.text.clone(), translation.source.clone());
    bar = bar
        .child(
            small(word("cancel"), ButtonVariant::Neutral)
                .on_press(|s: &mut State| s.features.tools.chatbox.composer.translation = None)
                .build(k)
                .key("chatbox-translation-cancel"),
        )
        .child(
            small(word("send"), ButtonVariant::Contrast)
                .disabled(busy)
                .on_press_tx(move |s: &mut State, tx| {
                    composer::send(s, message.clone(), source.clone(), tx);
                })
                .build(k)
                .key("chatbox-translation-send"),
        );
    Some(block.child(bar))
}

pub(super) fn card_view(s: &State, chatbox: &Chatbox, k: &Kit, layer: &mut Vec<El>) -> El {
    let composer = &chatbox.composer;
    let translating = composer.translating();
    let pause = chatbox.status.as_ref().and_then(|status| status.pause_reason.as_deref());
    let max = CHATBOX_LIMITS.max_chars as usize;
    let count = crate::chatbox::char_count(&composer.input.text);
    let trimmed = composer.input.text.trim();

    let mut controls = translation_controls(s, chatbox, k, layer);
    controls.push(options(s, chatbox, k, layer));

    let area = TextArea::new(&composer.input)
        .label(word("title"))
        .placeholder(word("placeholder"))
        .width(None)
        .auto_grow(3, 6)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.tools.chatbox.composer.input })
        .on_key(composer::key)
        .on_change(|s: &mut State, _tx| composer::changed(s));

    let hint = match pause {
        Some(reason) => model::pause_hint(reason),
        None if translating => word("hint_translate"),
        None => word("hint_direct"),
    };
    let mut bar = row()
        .key("chatbox-composer-bar")
        .w_full()
        .gap(8.0)
        .items_center()
        .child(note(k, hint).grow(1.0).min_w(0.0));
    // Shown while translating too: a longer text cannot be kept as a phrase.
    bar = bar.child(counter(k, count, max).key("chatbox-count"));
    if composer.translation.is_none() {
        let blocked = !translating && pause.is_some();
        let label = word(if translating { "translate" } else { "send" });
        bar = bar.child(
            small(label, ButtonVariant::Contrast)
                .disabled(blocked || composer.busy.is_some() || trimmed.is_empty())
                .on_press_tx(composer::submit)
                .build(k)
                .key("chatbox-send"),
        );
    }

    let can_save = chatbox.config.as_ref().is_some_and(|config| {
        let phrases = &config.messages.quick_phrases;
        !trimmed.is_empty()
            && crate::chatbox::char_count(trimmed) <= max
            && phrases.len() < CHATBOX_LIMITS.max_quick_phrases as usize
            && !phrases.iter().any(|phrase| phrase == trimmed)
    });
    let mut body = vec![area.build(k).key("chatbox-message").w_full(), bar];
    body.extend(phrases(chatbox, k, can_save));
    body.extend(translation(chatbox, k));
    card(k, "composer", word("title"), controls, body)
}
