//! The conversation, or what to do to start one.

use rune::{El, ScrollSpec, col, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::{message, panel, prompts};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

fn settings_button(k: &Kit, variant: ButtonVariant) -> El {
    Button::new(i18n::display("assistant.open_settings"))
        .variant(variant)
        .control_size(ControlSize::Small)
        .on_press_tx(panel::open_settings)
        .build(k)
        .key("assistant-settings")
}

/// What an empty chat says: how to connect a model, or what to ask.
fn start(s: &State, k: &Kit) -> El {
    let chat = &s.features.assistant.chat;
    if chat.endpoints_loaded && !chat.has_runtime() {
        let how = if chat.endpoints.iter().all(|e| e.models.is_empty()) {
            i18n::t(
                "ui.assistant.setup_how",
                "Add an LLM endpoint in AI settings (its address, and a key if it needs one), \
                 detect its models, then pick a model below.",
            )
        } else {
            i18n::display("assistant.not_configured")
        };
        return ui::empty(
            k,
            &icons::MESSAGE_CIRCLE,
            &i18n::display("assistant.setup_title"),
            &how,
            Some(settings_button(k, ButtonVariant::Contrast)),
        );
    }
    ui::empty(
        k,
        &icons::MESSAGE_CIRCLE,
        &i18n::display("assistant.empty_title"),
        &i18n::display("assistant.empty_description"),
        None,
    )
}

pub fn build(s: &State, k: &Kit) -> El {
    let chat = &s.features.assistant.chat;
    let session = chat.active.as_deref().unwrap_or_default();
    let messages = chat.transcript().map_or(&[][..], |t| &t.messages);
    let frame = col().key("assistant-body").w_full().grow(1.0).min_h(0.0);
    if messages.is_empty() {
        return frame.child(start(s, k).grow(1.0).min_h(0.0));
    }
    let retry = chat.transcript().and_then(|t| t.retry_prompt()).filter(|_| !chat.active_busy());
    let mut list = col().key(format!("turns-{session}")).w_full().max_w(720.0).padding(16.0).gap(20.0);
    for (index, turn) in messages.iter().enumerate() {
        let again = retry.clone().filter(|_| index + 1 == messages.len());
        list = list.child(message::build(s, k, session, turn, again));
    }
    let follow = prompts::follow_ups(s);
    if !follow.is_empty() {
        list = list.child(prompts::follow_up_list(k, follow));
    }
    if chat.active_busy() && messages.last().is_some_and(|m| m.user) {
        list = list.child(message::waiting(k, "assistant.pending"));
    }
    let scroller = col()
        .key("assistant-transcript")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .scroll(ScrollSpec::stick_bottom())
        .on_at_bottom(|s: &mut State, at_end| s.features.assistant.chat.away_from_end = !at_end)
        .child(list);
    let mut all = frame.child(scroller);
    if chat.away_from_end {
        all = all.child(
            row().w_full().justify_end().px(16.0).child(
                Button::new(i18n::display("assistant.scroll_to_latest"))
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .icon(&icons::ARROW_DOWN)
                    .on_press_tx(|_s: &mut State, tx| tx.scroll_to_bottom("assistant-transcript"))
                    .build(k)
                    .key("assistant-latest"),
            ),
        );
    }
    // A chat that already has turns keeps them when the model goes away.
    if chat.endpoints_loaded && !chat.has_runtime() {
        all = all.child(
            row().w_full().justify_end().px(16.0).py(4.0).gap(8.0).items_center()
                .child(
                    rune::text(i18n::display("assistant.not_configured"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                )
                .child(settings_button(k, ButtonVariant::Neutral)),
        );
    }
    all
}
