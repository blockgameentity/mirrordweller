//! The assistant feature: a panel over the right side of the window where the
//! user asks about their own history, and translating what others wrote.
//!
//! The top bar toggles `s.assistant.open`.

mod actions;
mod cards;
mod charts;
mod chat;
mod composer;
mod demo;
mod events;
mod history;
mod links;
mod mentioned;
mod message;
mod model;
mod model_menu;
mod panel;
mod prompts;
mod runtime;
mod shots;
mod sidebar;
mod telemetry;
#[cfg(test)]
mod tests;
mod toolbar;
mod transcript;
mod translate;
mod translate_view;
mod wire;

use rune::Tx;

use super::Feature;
use crate::backend::events::Event;
use crate::entitydialog::Kind;
use crate::state::State;

pub use demo::demo;
pub use translate::{translate, translating, translation, translation_note};
pub use translate_view::translation_status;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    pub translations: translate::Translations,
    chat: chat::Chat,
}

pub static FEATURE: Feature =
    Feature { overlays: panel::overlays, on_event, ..Feature::named("assistant") };

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    events::on_event(s, event);
}

fn mention(kind: Kind, id: &str, name: &str) -> Option<chat::Mention> {
    let kind = match kind {
        Kind::User => "user",
        Kind::World => "world",
        Kind::Group | Kind::Avatar => return None,
    };
    Some(chat::Mention { name: name.to_owned(), kind, id: id.to_owned() })
}

/// Opens the panel to ask about a person or a world.
pub fn ask_about(s: &mut State, kind: Kind, id: &str, name: &str, tx: &mut Tx) {
    let target = mention(kind, id, name);
    prompts::start(s, prompts::Draft { screenshots: false, target }, tx);
}

/// Opens the panel to ask about screenshots, all of them or those of one person
/// or world.
pub fn ask_about_screenshots(s: &mut State, about: Option<(Kind, &str, &str)>, tx: &mut Tx) {
    let target = about.and_then(|(kind, id, name)| mention(kind, id, name));
    prompts::start(s, prompts::Draft { screenshots: true, target }, tx);
}
