//! Discord names, the friend list and the user's own avatars, as text to copy
//! or save.

use std::collections::HashMap;

use rune::{El, TextEdit, Tx};
use rune_kit::{ButtonVariant, Kit, SegmentedControl, Spinner, TextArea};
use vrcx_0_application::avatars::MyAvatarsInput;
use vrcx_0_core::OwnerId;

use super::export_model::{self as model, Person};
use super::frame::{Frame, actions, button_if, retry, warning, words};
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub(super) struct Export {
    pub load: Load,
    pub text: TextEdit,
    /// The friend list in its other format.
    pub json: TextEdit,
    pub show_json: bool,
    pub generation: u64,
}

fn begin(s: &mut State) -> u64 {
    let data = &mut s.features.tooldialogs.export;
    let generation = data.generation + 1;
    *data = Export { load: Load::Loading, generation, ..Export::default() };
    generation
}

fn finish(s: &mut State, generation: u64, result: Result<(String, String), String>) {
    let data = &mut s.features.tooldialogs.export;
    if data.generation != generation {
        return;
    }
    match result {
        Ok((text, json)) => {
            data.text = TextEdit::new(text);
            data.json = TextEdit::new(json);
            data.load = Load::Ready;
        }
        Err(error) => data.load = Load::Failed(error),
    }
}

/// The friends in the order VRChat lists them, or by name before that is known.
pub(super) fn friends(s: &State) -> Vec<Person> {
    let roster = &s.store.roster;
    let listed: Vec<&str> = s
        .store
        .session
        .as_ref()
        .and_then(|session| session.user["friends"].as_array())
        .map(|ids| ids.iter().filter_map(|id| id.as_str()).collect())
        .unwrap_or_default();
    let ids: Vec<&str> = if listed.is_empty() {
        roster.by_name().iter().map(|friend| friend.id.as_str()).collect()
    } else {
        listed
    };
    ids.into_iter()
        .map(|id| {
            let friend = roster.friends.get(id);
            Person {
                id: id.to_owned(),
                name: friend.map(|friend| friend.name.clone()).unwrap_or_default(),
                status: friend.map(|friend| friend.status_text.clone()).unwrap_or_default(),
            }
        })
        .collect()
}

pub(super) fn load_discord(s: &mut State) {
    let generation = begin(s);
    let people = friends(s);
    let me = s.store.me().to_owned();
    s.backend.blocking(
        "app__friend_profile_bio_list",
        move |host| {
            if me.is_empty() {
                return Ok(Vec::new());
            }
            host.local_data()
                .profile_bio_list(OwnerId::new(me))
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            let text = result.map(|rows| {
                let bios: HashMap<String, String> =
                    rows.into_iter().map(|row| (row.user_id, row.bio)).collect();
                (model::discord_csv(&people, &bios), String::new())
            });
            finish(s, generation, text);
        },
    );
}

pub(super) fn load_friends(s: &mut State) {
    let generation = begin(s);
    let people = friends(s);
    s.backend.blocking(
        "app__memo_list_users",
        |host| host.local_data().memo_list_users().map_err(|error| error.to_string()),
        move |s, result, _tx| {
            let text = result
                .map(|rows| {
                    let memos: HashMap<String, String> =
                        rows.into_iter().map(|row| (row.user_id, row.memo)).collect();
                    (model::friends_csv(&people, &memos), model::friends_json(&people))
                })
                .map_err(|error| {
                    format!(
                        "{} {error}",
                        words("host.tools_dialogs.toast.failed_to_export_friends_list")
                    )
                });
            finish(s, generation, text);
        },
    );
}

pub(super) fn load_avatars(s: &mut State) {
    let generation = begin(s);
    s.backend.call(
        "app__my_avatars_get",
        |host| async move {
            let input = MyAvatarsInput {
                current_avatar_id: String::new(),
                previous_avatar_swap_time: 0.0,
            };
            host.avatars().my_avatars(input).await
        },
        move |s, result, _tx| {
            let text = result
                .map(|rows| (model::avatars_csv(&rows), String::new()))
                .map_err(|error| {
                    format!(
                        "{} {error}",
                        words("host.tools_dialogs.toast.failed_to_export_avatar_list")
                    )
                });
            finish(s, generation, text);
        },
    );
}

fn shown(s: &mut State) -> &mut TextEdit {
    let data = &mut s.features.tooldialogs.export;
    if data.show_json { &mut data.json } else { &mut data.text }
}

fn copy(s: &mut State, tx: &mut Tx) {
    let text = shown(s).text.clone();
    tx.copy(text);
    s.ui.toasts.success(crate::i18n::t("ui.tooldialogs.copied", "Copied to the clipboard"));
}

fn output(s: &State, k: &Kit, again: fn(&mut State)) -> Vec<El> {
    let data = &s.features.tooldialogs.export;
    match &data.load {
        Load::Failed(error) => vec![warning(k, error.clone()), retry(k, "export-retry", again)],
        Load::Idle | Load::Loading => vec![Spinner::new().build(k)],
        Load::Ready => {
            let edit = if data.show_json { &data.json } else { &data.text };
            vec![
                TextArea::new(edit)
                    .label(words("common.actions.copy"))
                    .rows(14)
                    .width(None)
                    .read_only(true)
                    .on_edit(shown)
                    .build(k)
                    .key("export-text"),
                actions([button_if(
                    k,
                    "export-copy",
                    &words("common.actions.copy"),
                    ButtonVariant::Contrast,
                    true,
                    copy,
                )]),
            ]
        }
    }
}

fn dialog(
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    header: &str,
    detail: &str,
    body: Vec<El>,
) {
    Frame {
        key,
        title: words(header),
        detail: Some(words(detail)),
        width: 720.0,
        body,
        footer: Vec::new(),
    }
    .build(k, layer);
}

pub(super) fn discord_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    dialog(
        k,
        layer,
        "discord-names",
        "dialog.discord_names.header",
        "dialog.discord_names.description",
        output(s, k, load_discord),
    );
}

pub(super) fn friends_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.export;
    let formats = [
        words("dialog.export_friends_list.csv"),
        words("dialog.export_friends_list.json"),
    ];
    let mut body = vec![
        SegmentedControl::new(&formats, Some(usize::from(data.show_json)))
            .on_pick(|s: &mut State, index, _tx| {
                s.features.tooldialogs.export.show_json = index == 1;
            })
            .build(k)
            .key("export-format"),
    ];
    body.extend(output(s, k, load_friends));
    dialog(
        k,
        layer,
        "export-friend-list",
        "dialog.export_friends_list.header",
        "dialog.export_friends_list.description",
        body,
    );
}

pub(super) fn avatars_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    dialog(
        k,
        layer,
        "export-own-avatars",
        "dialog.export_own_avatars.header",
        "dialog.export_own_avatars.description",
        output(s, k, load_avatars),
    );
}
