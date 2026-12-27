//! Which buttons a notification offers, in order.

use rune::Tx;

use crate::i18n;
use crate::notifications as rules;
use crate::state::State;
use crate::ui::icons;

use super::model::{Note, Response};
use super::{ops, ops_answers};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Act {
    Accept,
    Join,
    SendInvite,
    DeclineWithMessage { request: bool },
    ReplyBoop,
    Respond(Response),
    Hide,
    MarkSeen,
    Delete,
}

impl Act {
    pub fn key(&self) -> String {
        match self {
            Self::Accept => "accept".into(),
            Self::Join => "join".into(),
            Self::SendInvite => "invite".into(),
            Self::DeclineWithMessage { .. } => "decline-with-message".into(),
            Self::ReplyBoop => "reply-boop".into(),
            Self::Respond(r) => format!("response:{}:{}{}", r.kind, r.text, r.data),
            Self::Hide => "hide".into(),
            Self::MarkSeen => "mark-seen".into(),
            Self::Delete => "delete".into(),
        }
    }

    pub fn label(&self, kind: &str) -> String {
        let key = match self {
            Self::Accept => "view.notification.actions.accept",
            Self::Join => "side_panel.notification_center.join_now",
            Self::SendInvite => "view.notification.actions.invite",
            Self::DeclineWithMessage { .. } => "view.notification.actions.decline_with_message",
            Self::ReplyBoop => "view.notification.action.send_boop",
            Self::Respond(r) => {
                let label = rules::response_label(&r.text, &r.kind);
                return if label.starts_with("view.") { i18n::display(&label) } else { label };
            }
            Self::Hide if kind == "friendRequest" => "view.notification.actions.ignore",
            Self::Hide if rules::awaits_answer(kind) => "view.notification.actions.decline",
            Self::Hide => "view.notification.responses.acknowledge_and_dismiss",
            Self::MarkSeen => "view.notification.action.mark_seen",
            Self::Delete => "view.notification.actions.delete_log",
        };
        i18n::display(key)
    }

    pub fn icon(&self) -> &'static rune::Icon {
        match self {
            Self::Accept => &icons::CHECK,
            Self::Join => &icons::ROCKET,
            Self::SendInvite => &icons::SEND,
            Self::DeclineWithMessage { .. } => &icons::MESSAGE_SQUARE_TEXT,
            Self::ReplyBoop => &icons::HAND,
            Self::Respond(_) => &icons::MESSAGE_CIRCLE,
            Self::Hide => &icons::X,
            Self::MarkSeen => &icons::CHECK_CHECK,
            Self::Delete => &icons::TRASH2,
        }
    }

    pub fn run(&self, s: &mut State, id: &str, tx: &mut Tx) {
        match self {
            Self::Accept => ops_answers::accept_friend(s, id),
            Self::Join => ops_answers::join(s, id, tx),
            Self::SendInvite => ops_answers::send_invite(s, id),
            Self::DeclineWithMessage { request } => {
                ops_answers::decline_with_message(s, id, *request, tx);
            }
            Self::ReplyBoop => ops_answers::reply_boop(s, id, tx),
            Self::Respond(response) => ops_answers::respond(s, id, response.clone(), tx),
            Self::Hide => ops_answers::hide(s, id),
            Self::MarkSeen => ops::mark_seen(s, id),
            Self::Delete => ops::delete(s, id),
        }
    }
}

/// The answers to offer. Deleting the log entry is separate, see [`deletable`].
pub(super) fn offered(note: Note, me: &str, can_invite: bool, now: i64) -> Vec<Act> {
    let kind = note.kind();
    let remote = note.sender_id() != me;
    let boop = remote && kind == "boop" && !note.sender_id().is_empty();
    if !remote || (note.expired(now) && !boop) {
        return Vec::new();
    }
    let mut list = Vec::new();
    if kind == "friendRequest" {
        list.push(Act::Accept);
    }
    if kind == "requestInvite" && can_invite {
        list.push(Act::SendInvite);
    }
    if kind == "invite" && note.place().is_some() {
        list.push(Act::Join);
    }
    let invitation = kind == "invite" || kind == "requestInvite";
    let declinable = rules::can_decline(&kind, &note.str("link"));
    if invitation {
        // The plain answers come first, so each is one click.
        if declinable {
            list.push(Act::Hide);
        }
        list.push(Act::DeclineWithMessage { request: kind == "requestInvite" });
    }
    if boop {
        list.push(Act::ReplyBoop);
    }
    // The boop's own reply does what the first answer does.
    let answered = |it: &Response| boop && it.replies_to_boop();
    list.extend(note.responses().into_iter().filter(|it| !answered(it)).map(Act::Respond));
    // A notice that brings its own way to put it away needs no second one.
    let puts_away = !rules::awaits_answer(&kind) && note.dismiss_response().is_some();
    if declinable && !invitation && !puts_away {
        list.push(Act::Hide);
    }
    let marks = rules::is_invite_type(Some(&kind))
        || ((kind == "friendRequest" || kind == "boop") && note.unseen(now));
    if marks {
        list.push(Act::MarkSeen);
    }
    list
}

/// A friend request can only be removed from the log once it expired.
pub(super) fn deletable(note: Note, now: i64) -> bool {
    !matches!(note.kind().as_str(), "friendRequest" | "ignoredFriendRequest") || note.expired(now)
}
