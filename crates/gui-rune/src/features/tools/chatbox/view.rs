//! The chatbox page: the preview and message box beside the cards that decide
//! what is shown.

use rune::{El, ScrollSpec, TextEdit, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Popover, Spinner, TextInput};
use vrcx_0_application_game::chatbox::CHATBOX_LIMITS;

use super::view_cards::{self, card, note, say};
use super::{edit, load, set_enabled, view_composer, view_pages, Chatbox};
use crate::features::tools::common;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const CONNECTION: &str = "chatbox-connection";
/// Below this the page is one column.
const TWO_COLUMNS: f32 = 800.0;
const WIDEST: f32 = 1200.0;

fn connection(s: &State, chatbox: &Chatbox, k: &Kit, layer: &mut Vec<El>) -> El {
    let open = s.ui.is_open(CONNECTION);
    let label = say("settings.connection");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press(|s: &mut State| s.ui.toggle(CONNECTION))
        .build(k)
        .key(CONNECTION);
    let mut popover = Popover::new(CONNECTION)
        .label(label.clone())
        .title(label)
        .trigger(trigger)
        .open(open)
        .padding(12.0)
        .on_close(|s: &mut State| {
            // The boxes go away without losing focus first.
            edit::commit_host(s);
            edit::commit_port(s);
            s.ui.open = None;
        });
    if open {
        let field = |key: &'static str, label: String, width: f32, commit: fn(&mut State)| {
            chatbox.drafts.get(key).map(|draft| {
                col()
                    .key(format!("chatbox-{key}-field"))
                    .gap(3.0)
                    .child(note(k, label.clone()))
                    .child(
                        TextInput::new(draft)
                            .label(label)
                            .width(Some(width))
                            .on_edit(move |s: &mut State| -> &mut TextEdit {
                                s.features.tools.chatbox.drafts.edit(key)
                            })
                            .on_blur(move |s: &mut State, _| commit(s))
                            .on_submit(move |s: &mut State, _| commit(s))
                            .build(k)
                            .key(format!("chatbox-{key}")),
                    )
            })
        };
        let body = row()
            .key("chatbox-connection-body")
            .gap(8.0)
            .children(field("host", say("settings.host"), 180.0, edit::commit_host))
            .children(field("port", say("settings.port"), 90.0, edit::commit_port));
        popover = popover.child(body);
    }
    popover.build(k, layer)
}

pub fn actions(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let chatbox = &s.features.tools.chatbox;
    let Some(config) = &chatbox.config else { return Vec::new() };
    let on = config.enabled;
    let label = say("enabled");
    let mut actions = Vec::new();
    // The switch beside it already says that it is off.
    let status = chatbox.status.as_ref().map(|status| status.label_key());
    if let Some(status) = status.filter(|key| *key != "view.tools.chatbox.status.off") {
        actions.push(
            text(i18n::display(status))
                .key("chatbox-status")
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    actions.push(text(label.clone()).font(k.ty.ui).color(k.c.text_base));
    actions.push(common::switch(k, "chatbox-enabled", &label, on, move |s, _tx| {
        set_enabled(s, !on);
    }));
    actions.push(connection(s, chatbox, k, layer));
    actions
}

fn preview(chatbox: &Chatbox, k: &Kit) -> El {
    let status = chatbox.status.as_ref();
    let shown = status.map_or("", |status| status.preview.as_str());
    let screen = if shown.is_empty() {
        text(say("preview.empty")).font(k.ty.ui).color(k.c.text_muted).wrap()
    } else {
        // The chatbox in game is a dark bubble in either theme.
        col()
            .max_w(260.0)
            .px(12.0)
            .py(8.0)
            .radius(10.0)
            .fill(crate::ui::kit::rgb(0x0017_1717))
            .items_center()
            .child(text(shown.to_owned()).font(k.ty.ui).color(crate::ui::kit::rgb(0x00ff_ffff)).wrap())
    };
    let stage = col()
        .key("chatbox-preview-stage")
        .w_full()
        .min_h(90.0)
        .padding(10.0)
        .center()
        .radius(8.0)
        .fill(k.c.surface_raised)
        .child(screen);

    let mut facts = i18n::display_with(
        "view.tools.chatbox.preview.characters",
        &[
            ("count", &crate::chatbox::char_count(shown).to_string()),
            ("max", &CHATBOX_LIMITS.max_chars.to_string()),
        ],
    );
    if let Some((status, number)) = status.filter(|it| it.page_count > 1).and_then(|it| it.page_number.map(|n| (it, n))) {
        let page = i18n::display_with(
            "view.tools.chatbox.preview.page",
            &[("current", &number.to_string()), ("total", &status.page_count.to_string())],
        );
        facts.push_str(&format!(" · {page}"));
    }
    let mut foot = row().w_full().gap(8.0).child(note(k, facts).grow(1.0).min_w(0.0));
    if let Some(seconds) = status.and_then(|it| it.next_page_in(chatbox.seconds_since_status)) {
        let words = i18n::display_with(
            "view.tools.chatbox.preview.next_page",
            &[("seconds", &seconds.to_string())],
        );
        foot = foot.child(text(words).font(k.ty.small).color(k.c.text_muted));
    }
    card(k, "preview", say("preview.title"), Vec::new(), vec![stage, foot])
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chatbox = &s.features.tools.chatbox;
    if chatbox.config.is_none() {
        let content = match &chatbox.load_failed {
            Some(error) => ui::empty(
                k,
                &icons::MESSAGE_SQUARE_TEXT,
                &say("load_failed"),
                error,
                Some(
                    Button::new(i18n::display("common.action.retry"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(load)
                        .build(k)
                        .key("chatbox-retry"),
                ),
            ),
            None => col()
                .key("chatbox-loading")
                .w_full()
                .h_full()
                .center()
                .child(Spinner::new().build(k)),
        };
        return ui::page("chatbox", None, content);
    }

    let wide = chatbox.width >= TWO_COLUMNS;
    let left = col()
        .key("chatbox-left")
        .gap(12.0)
        .child(preview(chatbox, k))
        .child(view_composer::card_view(s, chatbox, k, layer));
    let right = col()
        .key("chatbox-right")
        .gap(12.0)
        .child(view_pages::card_view(s, chatbox, k, layer))
        .child(view_cards::afk(chatbox, k))
        .child(view_cards::heart_rate(chatbox, k));
    let columns = if wide {
        row()
            .items_start()
            .child(left.w((chatbox.width.min(WIDEST) - 52.0) * 5.0 / 12.0))
            .child(right.grow(1.0).min_w(0.0))
    } else {
        col().child(left.w_full()).child(right.w_full())
    };
    let content = col()
        .key("chatbox-scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(crate::ui::edge())
        .pb(16.0)
        .scroll(ScrollSpec::default())
        .on_layout(|s: &mut State, rect| s.features.tools.chatbox.width = rect[2])
        .child(columns.key("chatbox-columns").w_full().max_w(WIDEST).gap(12.0));
    ui::page("chatbox", None, content)
}
