//! Invites, invite requests, boops, launching into an instance and the record
//! of past instances. Other features reach all of it through the functions here.

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::entitydialog::Kind;
use crate::state::State;

mod body;
mod closed;
mod demo;
mod menu;
mod boop;
mod boop_view;
mod common;
mod compose;
mod compose_view;
pub(crate) mod config;
mod history;
mod history_model;
mod history_view;
mod invite;
mod invite_view;
mod launch;
mod launch_avatars;
mod launch_view;
mod send;
mod templates;
mod templates_view;
mod translate;
#[cfg(test)]
mod tests;

pub(crate) use common::{concrete, current_location, field, may_invite, vrchat_json};
pub use demo::{
    demo_boop, demo_invite, demo_launch, demo_messages, demo_past_details, demo_past_instances,
    demo_picker,
};
pub use menu::{launch_menu, launch_menu_closing};
pub(crate) use menu::join;
pub(crate) use compose::{Picked, Use};
pub(crate) use templates::MessageKind;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    invite: Option<invite::Dialog>,
    compose: Option<compose::Compose>,
    manage: Option<templates::Manager>,
    boop: Option<boop::Boop>,
    launch: Option<launch::Launch>,
    history: Option<history::History>,
    /// The template being edited.
    draft: rune::TextEdit,
    /// Tells a late answer that its dialog has since been replaced.
    generation: u64,
    /// `world:instance` of the group instances that are closed.
    closed: std::collections::HashSet<String>,
}

impl Slice {
    fn next(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }
}

pub static FEATURE: Feature = Feature { overlays, on_event: closed::on_event, ..Feature::named("invites") };

/// Invites `user_ids` to `location` (empty: where the user is now). With nobody
/// named, asks whom to invite.
pub fn invite_to_instance(s: &mut State, location: &str, user_ids: Vec<String>, tx: &mut Tx) {
    let location = if location.is_empty() { current_location(s) } else { location.to_owned() };
    if concrete(&location).is_none() {
        s.ui.toasts.error(crate::i18n::display(
            "dialog.invite.error.cannot_invite_location_is_not_a_concrete_instance",
        ));
        return;
    }
    if user_ids.is_empty() {
        invite::open(s, location, tx);
    } else {
        send::batch(s, location, String::new(), String::new(), user_ids, tx);
    }
}

/// Invites one person here with a message template and an optional picture.
pub fn invite_with_message(s: &mut State, user_id: &str, name: &str, tx: &mut Tx) {
    send::invite_with_message(s, user_id, name, tx);
}

/// Asks someone for an invite, plainly or after choosing a message.
pub fn request_invite(s: &mut State, user_id: &str, name: &str, with_message: bool, tx: &mut Tx) {
    send::request_invite(s, user_id, name, with_message, tx);
}

/// Opens the launch dialog for `location`.
pub fn launch(s: &mut State, location: &str, tx: &mut Tx) {
    launch::open(s, location, launch::Given::default(), tx);
}

/// The launch dialog for a link that brought its own short name or launch token, which
/// some instances cannot be joined without.
pub fn launch_linked(
    s: &mut State,
    location: &str,
    short_name: String,
    token: String,
    tx: &mut Tx,
) {
    launch::open(s, location, launch::Given { short_name, token }, tx);
}

/// Opens the emoji picker for a boop.
pub fn boop(s: &mut State, user_id: &str, name: &str, tx: &mut Tx) {
    boop::open(s, user_id, name, None, tx);
}

/// Opens the emoji picker to answer a received boop notification.
pub(crate) fn boop_back(
    s: &mut State,
    user_id: &str,
    name: &str,
    target: vrcx_0_application::social::NotificationTarget,
    tx: &mut Tx,
) {
    boop::open(s, user_id, name, Some(target), tx);
}

/// The record of past instances of a world or group, or with a person.
pub fn previous_instances(s: &mut State, kind: Kind, id: &str, title: &str, tx: &mut Tx) {
    history::open(s, kind, id, title, tx);
}

/// Opens the editor of the user's invite message templates.
pub fn edit_messages(s: &mut State, tx: &mut Tx) {
    templates::open_manager(s, tx);
}

/// Asks for one of the user's message templates, then runs `on_use`, which must
/// report back through [`message_sent`].
pub(crate) fn pick_message(
    s: &mut State,
    kind: MessageKind,
    target: &str,
    with_image: bool,
    on_use: Use,
    tx: &mut Tx,
) {
    compose::open(s, kind, target, with_image, on_use, tx);
}

/// Ends the dialog [`pick_message`] opened, or shows why sending failed.
pub(crate) fn message_sent(s: &mut State, result: Result<(), String>) {
    compose::finished(s, result);
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    history_view::build(s, k, layer);
    launch_view::build(s, k, layer);
    invite_view::build(s, k, layer);
    compose_view::build(s, k, layer);
    boop_view::build(s, k, layer);
    templates_view::build(s, k, layer);
}

/// Whether the account may attach pictures to messages.
pub(crate) fn supporter(s: &State) -> bool {
    boop::supporter(s)
}

pub(crate) use body::body as dialog_body;
