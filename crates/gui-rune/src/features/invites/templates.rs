//! The twelve message templates VRChat keeps for each kind of message.

use chrono::{DateTime, Utc};
use rune::{TextEdit, Tx};
use serde_json::Value;
use vrcx_0_contracts::vrchat_requests::InviteMessageType;

use crate::i18n;
use crate::state::State;
use crate::store::Load;

use super::{common, translate};

/// VRChat's limit on a template.
pub(super) const MAX_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum MessageKind {
    /// Sent with an invite.
    #[default]
    Message,
    /// Sent with a request for an invite.
    Request,
    /// Sent when turning a request down.
    RequestResponse,
    /// Sent when turning an invite down.
    Response,
}

impl MessageKind {
    pub(super) const ALL: [Self; 4] =
        [Self::Message, Self::Request, Self::RequestResponse, Self::Response];

    fn api(self) -> InviteMessageType {
        match self {
            Self::Message => InviteMessageType::Message,
            Self::Request => InviteMessageType::Request,
            Self::RequestResponse => InviteMessageType::RequestResponse,
            Self::Response => InviteMessageType::Response,
        }
    }

    pub(super) fn tab_label(self) -> String {
        i18n::display(match self {
            Self::Message => "dialog.edit_invite_messages.invite_message_tab",
            Self::Request => "dialog.edit_invite_messages.invite_request_tab",
            Self::RequestResponse => "dialog.edit_invite_messages.invite_request_response_tab",
            Self::Response => "dialog.edit_invite_messages.invite_response_tab",
        })
    }

    pub(super) fn title(self) -> String {
        i18n::display(match self {
            Self::Message => "dialog.invite_message.header",
            Self::Request => "dialog.invite_request_message.header",
            Self::RequestResponse => "dialog.invite_request_response_message.header",
            Self::Response => "dialog.invite_response_message.header",
        })
    }

    pub(super) fn action(self) -> String {
        i18n::display(match self {
            Self::Request => "dialog.user.actions.request_invite",
            _ => "dialog.edit_send_invite_message.send",
        })
    }

    /// A reply must say something.
    pub(super) fn needs_text(self) -> bool {
        matches!(self, Self::Response | Self::RequestResponse)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Template {
    pub slot: i32,
    pub message: String,
    pub updated_at: String,
}

/// VRChat answers with a list, an object holding one, or an object of them.
pub(super) fn parse(value: &Value) -> Vec<Template> {
    let rows: Vec<&Value> = match value {
        Value::Array(rows) => rows.iter().collect(),
        Value::Object(map) => match map.get("messages").and_then(Value::as_array) {
            Some(rows) => rows.iter().collect(),
            None => map.values().collect(),
        },
        _ => Vec::new(),
    };
    let mut templates: Vec<Template> = rows
        .into_iter()
        .filter(|row| row.is_object())
        .enumerate()
        .filter_map(|(index, row)| {
            let slot = ["slot", "messageSlot", "requestSlot"]
                .iter()
                .find_map(|key| row.get(*key))
                .map_or(Some(index as i64), |slot| {
                    slot.as_i64().or_else(|| slot.as_str()?.parse().ok())
                })?;
            let text = |a: &str, b: &str| {
                let first = common::field(row, a);
                if first.is_empty() { common::field(row, b) } else { first }
            };
            Some(Template {
                slot: i32::try_from(slot).ok()?,
                message: text("message", "text"),
                updated_at: text("updatedAt", "updated_at"),
            })
        })
        .collect();
    templates.sort_by_key(|template| template.slot);
    templates
}

/// How long until a template may be edited again: VRChat allows it hourly.
pub(super) fn cooldown(updated_at: &str, now: DateTime<Utc>) -> Option<String> {
    if updated_at.is_empty() {
        return None;
    }
    // VRChat writes the offset of its own templates without a colon.
    let updated = DateTime::parse_from_rfc3339(updated_at)
        .or_else(|_| DateTime::parse_from_str(updated_at, "%Y-%m-%dT%H:%M:%S%.f%z"))
        .ok()?;
    let left = updated.with_timezone(&Utc) + chrono::Duration::hours(1) - now;
    (left.num_milliseconds() > 0).then(|| {
        let minutes = (left.num_milliseconds() + 59_999) / 60_000;
        crate::i18n::duration::text(minutes * 60_000)
    })
}

/// One kind's templates, as a dialog shows them.
#[derive(Debug, Clone, Default)]
pub(super) struct List {
    pub generation: u64,
    pub kind: MessageKind,
    pub load: Load,
    pub rows: Vec<Template>,
    pub editing: Option<i32>,
    pub saving: bool,
    pub edit_error: String,
    pub translation: translate::State,
}

impl List {
    pub(super) fn row(&self, slot: i32) -> Option<&Template> {
        self.rows.iter().find(|row| row.slot == slot)
    }
}

/// The dialog that edits every kind.
#[derive(Debug, Clone, Default)]
pub(super) struct Manager {
    pub list: List,
}

/// Which dialog's list a handler means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    Compose,
    Manager,
}

pub(super) fn list_mut(s: &mut State, owner: Owner) -> Option<&mut List> {
    let slice = &mut s.features.invites;
    match owner {
        Owner::Compose => slice.compose.as_mut().map(|compose| &mut compose.list),
        Owner::Manager => slice.manage.as_mut().map(|manager| &mut manager.list),
    }
}

/// The list `generation` belongs to, if a dialog still shows it.
fn find(s: &mut State, generation: u64) -> Option<&mut List> {
    let slice = &mut s.features.invites;
    let compose = slice.compose.as_mut().map(|compose| &mut compose.list);
    let manage = slice.manage.as_mut().map(|manager| &mut manager.list);
    compose.into_iter().chain(manage).find(|list| list.generation == generation)
}

pub(super) fn open_manager(s: &mut State, _tx: &mut Tx) {
    s.features.invites.manage = Some(Manager::default());
    load(s, Owner::Manager, MessageKind::Message);
}

pub(super) fn load(s: &mut State, owner: Owner, kind: MessageKind) {
    let generation = s.features.invites.next();
    let me = s.store.me().to_owned();
    let Some(list) = list_mut(s, owner) else { return };
    let rows = if list.kind == kind { std::mem::take(&mut list.rows) } else { Vec::new() };
    *list = List { generation, kind, rows, load: Load::Loading, ..List::default() };
    if me.is_empty() {
        list.load = Load::Failed(i18n::display(
            "dialog.user.error.cannot_load_message_templates_no_current_user_session_is_available",
        ));
        return;
    }
    translate::prepare(s, generation);
    s.backend.call(
        "app__vrchat_tools_invite_messages_get",
        move |host| async move {
            let response = host.vrchat_remote().invite_messages(me, kind.api()).await;
            common::vrchat_json(response)
        },
        move |s, result, _tx| {
            let Some(list) = find(s, generation) else { return };
            match result {
                Ok(json) => {
                    list.rows = parse(&json);
                    list.load = Load::Ready;
                }
                Err(error) => {
                    list.rows = Vec::new();
                    list.load = Load::Failed(error);
                }
            }
        },
    );
}

pub(super) fn translation_of(s: &mut State, generation: u64) -> Option<&mut translate::State> {
    find(s, generation).map(|list| &mut list.translation)
}

pub(super) fn begin_edit(s: &mut State, owner: Owner, slot: i32) {
    let Some(list) = list_mut(s, owner) else { return };
    let Some(row) = list.row(slot) else { return };
    if cooldown(&row.updated_at, Utc::now()).is_some() {
        s.ui.toasts.error(i18n::display(
            "dialog.invite_message.error.this_message_template_is_on_cooldown_and_cannot_be_edited_yet",
        ));
        return;
    }
    let text = TextEdit::new(row.message.clone());
    list.editing = Some(slot);
    list.edit_error.clear();
    list.translation.result = None;
    s.features.invites.draft = text;
}

pub(super) fn save_edit(s: &mut State, owner: Owner) {
    let me = s.store.me().to_owned();
    let draft = s.features.invites.draft.text.clone();
    let Some(list) = list_mut(s, owner) else { return };
    let Some(slot) = list.editing else { return };
    let message = draft;
    let previous = list.row(slot).map(|row| row.message.clone()).unwrap_or_default();
    if message == previous {
        list.editing = None;
        return;
    }
    if message.chars().count() > MAX_LENGTH {
        list.edit_error = i18n::display_with(
            "dialog.invite_message.translate.too_long",
            &[("max", &MAX_LENGTH.to_string())],
        );
        return;
    }
    list.saving = true;
    list.edit_error.clear();
    let (generation, kind) = (list.generation, list.kind);
    s.backend.call(
        "app__vrchat_tools_invite_message_edit",
        move |host| async move {
            let response =
                host.vrchat_remote().edit_invite_message(me, kind.api(), slot, message).await;
            let rows = parse(&common::vrchat_json(response)?);
            let unchanged = rows.iter().any(|row| row.slot == slot && row.message == previous);
            if unchanged {
                return Err(i18n::display("dialog.edit_invite_messages.error.update_failed"));
            }
            Ok(rows)
        },
        move |s, result, _tx| {
            let Some(list) = find(s, generation) else { return };
            list.saving = false;
            match result {
                Ok(rows) => {
                    list.rows = rows;
                    list.editing = None;
                    s.ui.toasts.success(i18n::display("message.invite.message_updated"));
                }
                Err(error) => list.edit_error = error,
            }
        },
    );
}
