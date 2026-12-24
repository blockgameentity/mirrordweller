//! The chatbox page: what Mirrordweller writes into the in-game chatbox over OSC.

mod composer;
mod demo;
mod edit;
mod heart;
pub(super) mod model;
pub mod view;
mod view_cards;
mod view_composer;
mod view_formats;
mod view_order;
mod view_pages;
#[cfg(test)]
mod tests;

pub use demo::demo;
pub use heart::overlays;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rune::Tx;
use vrcx_0_application_game::chatbox::{ChatboxConfig, ChatboxFormats, ChatboxLinePreviewInput};

use crate::backend::events::Event;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Chatbox {
    config: Option<ChatboxConfig>,
    load_failed: Option<String>,
    /// The page is on screen.
    shown: bool,
    /// Counts visits, so that an old timer stops.
    visit: u64,
    save_sequence: u64,
    pending_saves: u32,
    status: Option<model::Status>,
    received: Option<Instant>,
    heart: Option<model::Heart>,
    heart_pending: bool,
    parameters: Option<heart::Parameters>,
    drafts: edit::Drafts,
    order: view_order::Order,
    composer: composer::Composer,
    /// Each preset as it would read in game.
    samples: Vec<String>,
    /// Cards the user opened or closed; the others follow what is switched on.
    cards: HashMap<&'static str, bool>,
    /// Width of the page body, to choose one column or two.
    width: f32,
    seconds_since_status: u64,
}

impl Chatbox {
    fn set_status(&mut self, status: model::Status) {
        self.status = Some(status);
        self.received = Some(Instant::now());
        self.seconds_since_status = 0;
    }
}

fn slice(s: &mut State) -> &mut Chatbox {
    &mut s.features.tools.chatbox
}

/// Called on every route change.
pub fn visible(s: &mut State, on: bool) {
    if slice(s).shown == on {
        return;
    }
    slice(s).shown = on;
    slice(s).visit += 1;
    previewing(s, on);
    if on {
        load(s);
        tick(s);
    } else {
        composer::set_typing(s, false);
        slice(s).parameters = None;
    }
}

fn previewing(s: &State, on: bool) {
    s.backend.blocking(
        "app__chatbox_previewing_set",
        move |host| {
            host.chatbox().set_previewing(on);
            Ok::<_, String>(())
        },
        |_, _, _| {},
    );
}

pub fn load(s: &mut State) {
    slice(s).load_failed = None;
    s.backend.blocking(
        "app__chatbox_editor_state_get",
        |host| {
            let chatbox = host.chatbox();
            let status = serde_json::to_value(chatbox.status()).map_err(|e| e.to_string())?;
            Ok::<_, String>((chatbox.editor_state().config, status))
        },
        |s, result, _tx| match result {
            Ok((config, status)) => {
                let chatbox = slice(s);
                if chatbox.pending_saves == 0 {
                    chatbox.drafts.sync(&config);
                    chatbox.config = Some(config);
                }
                if let Ok(Some(status)) = serde_json::from_value(status) {
                    chatbox.set_status(status);
                }
            }
            Err(error) => slice(s).load_failed = Some(error),
        },
    );
    composer::load(s);
    heart::load(s);
    render_samples(s);
}

fn render_samples(s: &State) {
    let inputs: Vec<ChatboxLinePreviewInput> = model::PRESETS
        .iter()
        .map(|preset| ChatboxLinePreviewInput {
            template: preset.template(),
            formats: preset.formats(ChatboxFormats::default()),
        })
        .collect();
    s.backend.blocking(
        "app__chatbox_samples_render",
        move |host| Ok::<_, String>(host.chatbox().render_samples(&inputs)),
        |s, result, _tx| match result {
            Ok(samples) => slice(s).samples = samples,
            Err(error) => tracing::warn!(%error, "could not render chatbox samples"),
        },
    );
}

/// Counts the preview down to the next page, once a second while shown.
fn tick(s: &State) {
    let visit = s.features.tools.chatbox.visit;
    s.backend.call(
        "chatbox_countdown_tick",
        |_| async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok::<_, String>(())
        },
        move |s, _, _| {
            let chatbox = slice(s);
            if chatbox.shown && chatbox.visit == visit {
                chatbox.seconds_since_status =
                    chatbox.received.map_or(0, |at| at.elapsed().as_secs());
                tick(s);
            }
        },
    );
}

/// The switch for the whole chatbox.
pub fn set_enabled(s: &mut State, on: bool) {
    edit::update(s, |config| config.enabled = on);
}

pub fn set_afk(s: &mut State, afk: bool) {
    if let Some(status) = slice(s).status.as_mut() {
        status.manual_afk = afk;
    }
    s.backend.blocking(
        "app__chatbox_afk_set",
        move |host| {
            host.chatbox().set_manual_afk(afk);
            Ok::<_, String>(())
        },
        |_, _, _| {},
    );
}

pub fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    match event.name.as_str() {
        "chatboxState" => {
            if let Some(status) = event.decode() {
                slice(s).set_status(status);
            }
        }
        "chatboxConfig" => {
            let chatbox = slice(s);
            if chatbox.pending_saves == 0 && chatbox.config.is_some() {
                if let Some(config) = event.decode::<ChatboxConfig>() {
                    chatbox.drafts.sync(&config);
                    chatbox.config = Some(config);
                }
            }
        }
        "heartRateState" => {
            if let Some(status) = event.decode() {
                slice(s).heart = Some(status);
            }
        }
        _ => {}
    }
}
