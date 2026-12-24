//! The profile's dialogs: note and memo, and reporting. The group ones are in
//! `dialogs_social`.

use rune::{El, TextEdit, Tx, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextField};
use serde_json::{Value, json};

use super::host::{body, load, say};
use super::model::text as field;
use super::{dialogs_moderation, dialogs_report, dialogs_social, head};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

pub(super) const NOTE_LIMIT: usize = 256;

/// How saving the note and saving the memo each went.
type Saved = (Result<(), String>, Result<(), String>);

#[derive(Debug, Clone)]
pub(super) enum Modal {
    Memo(Box<Memo>),
    Report(Box<Report>),
    GroupInvite(Box<dialogs_social::Invite>),
    GroupModeration(Box<Quick>),
}

#[derive(Debug, Clone, Default)]
pub(super) struct Memo {
    pub note: TextEdit,
    pub memo: TextEdit,
    pub saved_note: String,
    pub saving: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Report {
    pub load: Load,
    pub config: Value,
    pub category: String,
    pub reason: String,
    pub description: TextEdit,
    pub sending: bool,
}
#[derive(Debug, Clone, Default)]
pub(super) struct Quick {
    pub load: Load,
    pub out: Value,
    pub busy: String,
}


pub(super) fn close(s: &mut State) {
    s.features.profile.modal = None;
    s.ui.open = None;
}

pub(super) fn open_memo(s: &mut State) {
    let p = &mut s.features.profile;
    let note: String = field(&p.user, "note").chars().take(NOTE_LIMIT).collect();
    p.modal = Some(Modal::Memo(Box::new(Memo {
        note: TextEdit::new(note.clone()),
        memo: TextEdit::new(p.memo.clone()),
        saved_note: note,
        saving: false,
    })));
}

fn memo_edit(s: &mut State) -> Option<&mut Memo> {
    match s.features.profile.modal.as_mut() {
        Some(Modal::Memo(memo)) => Some(memo),
        _ => None,
    }
}

/// The note goes to VRChat, the memo stays on this machine; one failing does
/// not undo the other.
pub(super) fn save_memo(s: &mut State, _tx: &mut Tx) {
    let Some(dialog) = memo_edit(s) else { return };
    if dialog.saving {
        return;
    }
    dialog.saving = true;
    let note: String = dialog.note.text.chars().take(NOTE_LIMIT).collect();
    let memo = dialog.memo.text.to_owned();
    let changed = note != dialog.saved_note;
    let id = s.features.profile.id.clone();
    let (sent_note, sent_memo) = (note.clone(), memo.clone());
    load(
        s,
        "app__memo_save_user",
        move |host| async move {
            let note_result = if changed {
                let remote = host.vrchat_remote();
                body(remote.save_user_note(id.clone(), sent_note).await).map(drop)
            } else {
                Ok(())
            };
            let memo_result = host.local_data().memo_save_user(id, sent_memo).map_err(say);
            Ok((note_result, memo_result.map(drop)))
        },
        move |s, result: Result<Saved, String>, _tx| {
            let (note_result, memo_result) = match result {
                Ok(results) => results,
                Err(error) => (Err(error.clone()), Err(error)),
            };
            let p = &mut s.features.profile;
            if changed && note_result.is_ok() {
                super::model::merge(&mut p.user, &json!({ "note": note }));
            }
            if memo_result.is_ok() {
                p.memo = memo.clone();
            }
            let failed = note_result.as_ref().err().or_else(|| memo_result.as_ref().err());
            match failed {
                Some(error) => {
                    let error = error.clone();
                    if let Some(dialog) = memo_edit(s) {
                        dialog.saving = false;
                        if note_result.is_ok() {
                            dialog.saved_note = note;
                        }
                    }
                    s.ui.toasts.error(error);
                }
                None => {
                    close(s);
                    s.ui.toasts.success(i18n::display(if memo.is_empty() {
                        "dialog.user.toast.memo_cleared"
                    } else {
                        "dialog.user.toast.memo_saved"
                    }));
                }
            }
        },
    );
}

/// A dialog's contents, held in from the panel's edges as its header is.
pub(super) fn padded(content: El) -> El {
    col().w_full().px(16.0).pb(16.0).child(content)
}

/// The buttons at the foot of a dialog: cancel, then the one action.
pub(super) fn footer(
    k: &Kit,
    action: String,
    ready: bool,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .w_full()
        .gap(8.0)
        .pt(8.0)
        .child(spacer())
        .child(
            Button::new(i18n::display("common.actions.cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k)
                .key("modal-cancel"),
        )
        .child(
            Button::new(action)
                .variant(ButtonVariant::Submit)
                .disabled(!ready)
                .on_press_tx(act)
                .build(k)
                .key("modal-action"),
        )
}

fn memo_dialog(s: &State, k: &Kit, layer: &mut Vec<El>, memo: &Memo) {
    let note = TextField::new(i18n::display("dialog.user.info.note"), &memo.note)
        .multiline()
        .on_edit(|s: &mut State| match s.features.profile.modal.as_mut() {
            Some(Modal::Memo(memo)) => &mut memo.note,
            _ => &mut s.features.profile.json_search,
        })
        .build(k)
        .key("memo-note");
    let local = TextField::new(i18n::display("dialog.user.info.memo"), &memo.memo)
        .multiline()
        .on_edit(|s: &mut State| match s.features.profile.modal.as_mut() {
            Some(Modal::Memo(memo)) => &mut memo.memo,
            _ => &mut s.features.profile.json_search,
        })
        .build(k)
        .key("memo-memo");
    let count = memo.note.text.chars().count();
    Dialog::new("profile-memo", i18n::display("dialog.user.note_memo.header"))
        .open(true)
        .description(head::name(s))
        .width(440.0)
        .fit()
        .child(padded(
            col()
                .w_full()
                .gap(8.0)
                .child(note)
                .child(
                    text(format!("{count}/{NOTE_LIMIT}")).font(k.ty.small).color(if count > NOTE_LIMIT {
                        k.c.danger.icon
                    } else {
                        k.c.text_faint
                    }),
                )
                .child(local)
                .child(footer(
                    k,
                    i18n::display("common.actions.save"),
                    !memo.saving && count <= NOTE_LIMIT,
                    save_memo,
                )),
        ))
        .on_close(close)
        .build(k, layer);
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    match &s.features.profile.modal {
        Some(Modal::Memo(memo)) => memo_dialog(s, k, layer, memo),
        Some(Modal::Report(report)) => dialogs_report::report_dialog(s, k, layer, report),
        Some(Modal::GroupInvite(invite)) => dialogs_social::invite(s, k, layer, invite),
        Some(Modal::GroupModeration(quick)) => dialogs_moderation::moderation(s, k, layer, quick),
        None => {}
    }
}

pub(super) use dialogs_report::open_report;
pub(super) use dialogs_moderation::open_group_moderation;
pub(super) use dialogs_social::open_group_invite;
