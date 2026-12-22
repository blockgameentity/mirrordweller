//! The panel over the right side of the window: its header, the three columns
//! and what happens when it opens and closes.

use rune::{El, Key, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};

use super::chat::Chat;
use super::{actions, composer, mentioned, runtime, shots, sidebar, transcript};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;

/// The panel at its roomiest.
const WIDTH: f32 = 920.0;
/// Below this the list of chats and the mentions do not fit side by side.
const TWO_COLUMNS: f32 = 720.0;
const SIDEBAR: f32 = 200.0;
const ENTITIES: f32 = 224.0;
/// The top bar stays uncovered so its button can close the panel.
const TOP: f32 = 44.0;
/// The dock's width, so that someone opened from the chat can be seen.
const DOCK: f32 = 316.0;
const NARROW_DOCK: f32 = 264.0;

/// Loads what the panel shows, each time it appears.
fn opened(s: &mut State, tx: &mut Tx) {
    let owner = s.store.me().to_owned();
    let chat = &mut s.features.assistant.chat;
    chat.claim(&owner);
    chat.evict_idle();
    chat.probed = None;
    actions::refresh_sessions(s);
    runtime::load_endpoints(s);
    runtime::load_selection(s);
    if let Some(id) = s.features.assistant.chat.active.clone() {
        actions::open_session(s, &id, tx);
    }
    tx.focus("assistant-input", false);
}

pub fn close(s: &mut State) {
    s.assistant.open = false;
    s.ui.open = None;
    s.features.assistant.chat.evict_idle();
}

/// Leaves for the AI settings.
pub fn open_settings(s: &mut State, tx: &mut Tx) {
    close(s);
    crate::shell::go(s, Route::Settings, tx);
    crate::features::settings::jump(s, "ai.assistant.default-model", tx);
}

fn header(s: &State, k: &Kit) -> El {
    let chat = &s.features.assistant.chat;
    let title = chat
        .active
        .as_deref()
        .and_then(|id| chat.sessions.iter().find(|x| x.id == id))
        .map(|x| x.title.clone())
        .filter(|title| !title.is_empty());
    let panel_open = chat.transcript().is_some_and(|t| t.panel_open);
    let entities = i18n::display("assistant.entities_title");
    let mut line = row()
        .key("assistant-header")
        .w_full()
        .h(44.0)
        .px(12.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(text(i18n::display("assistant.title")).font(k.ty.body_medium).color(k.c.text_base));
    if let Some(title) = title {
        line = line.child(text(title).font(k.ty.ui).color(k.c.text_muted).truncate());
    }
    line = line.child(rune::spacer());
    if !chat.deleting.is_empty() {
        line = line
            .child(
                text(i18n::display("assistant.session_deleted"))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            )
            .child(
                Button::new(i18n::display("assistant.undo"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(actions::undo_delete)
                    .build(k)
                    .key("assistant-undo"),
            );
    }
    line.child(
        IconButton::new(&icons::PANEL_RIGHT)
            .label(entities.clone())
            .help(entities)
            .variant(if panel_open {
                IconButtonVariant::Neutral
            } else {
                IconButtonVariant::Ghost
            })
            .disabled(chat.active.is_none())
            .on_press(move |s: &mut State| actions::set_panel_open(s, !panel_open))
            .build(k)
            .key("assistant-entity-toggle"),
    )
    .child(
        IconButton::new(&icons::X)
            .label(i18n::display("assistant.close"))
            .help(i18n::display("assistant.close"))
            .variant(IconButtonVariant::Ghost)
            .on_press(close)
            .build(k)
            .key("assistant-close"),
    )
}

/// How wide the panel is and how far it stands off the right edge.
fn place(chat: &Chat, dock_shown: bool) -> (f32, f32) {
    let window = if chat.window > 0.0 { chat.window } else { 1280.0 };
    let dock = if window < 1000.0 { NARROW_DOCK } else { DOCK };
    let off = if dock_shown { dock } else { 0.0 };
    ((window - off).min(WIDTH), off)
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.assistant.open || !s.signed_in {
        return;
    }
    let chat = &s.features.assistant.chat;
    let (width, off) = place(chat, s.dialog.is_open() && s.side_panel_open);
    // Menus opened from inside the panel must be drawn over it.
    let mut over = Vec::new();
    let entities_shown = chat.transcript().is_some_and(|t| t.panel_open);
    let chats_shown = !entities_shown || width >= TWO_COLUMNS;
    let mut columns = row().w_full().grow(1.0).min_h(0.0).items_stretch();
    if chats_shown {
        columns = columns.child(sidebar::build(s, k, &mut over, SIDEBAR));
    }
    columns = columns.child(
        col()
            .key("assistant-chat")
            .grow(1.0)
            .w(0.0)
            .min_h(0.0)
            .child(transcript::build(s, k))
            .child(composer::build(s, k, &mut over)),
    );
    if entities_shown {
        columns = columns.child(mentioned::build(s, k, ENTITIES));
    }
    // Nothing to see or press: it only measures the window.
    layer.push(
        el().key("assistant-measure")
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(0.0)
            .on_layout(|s: &mut State, rect| s.features.assistant.chat.window = rect[2]),
    );
    layer.push(
        col()
            .key("assistant-panel")
            .role("dialog")
            .label(i18n::display("assistant.title"))
            .pin(None, Some(TOP), Some(off), Some(0.0))
            .w(width)
            .min_h(0.0)
            .fill(k.c.page)
            .border_sides([0.0, 0.0, 0.0, 1.0], k.c.border_strong)
            .on_mount(opened)
            .on_key(|s: &mut State, event, _tx| {
                let escape = event.key == Key::Escape;
                if escape {
                    close(s);
                }
                escape
            })
            .child(header(s, k))
            .child(columns),
    );
    layer.append(&mut over);
    shots::preview(s, k, layer);
}
