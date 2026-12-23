//! Avatars built for local testing that sit on this computer.

use rune::{El, ScrollSpec, TextEdit, col, row, text};
use rune_kit::{Dialog, IconButton, IconButtonVariant, Kit, Spinner, TextInput};
use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;
use vrcx_0_host_desktop::local_test_avatars::{self, LocalTestAvatarOutput};

use super::model::date_text;
use crate::bytes::format_bytes;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, Confirm, icons};

#[derive(Debug, Clone, Default)]
pub struct Local {
    pub load: Load,
    pub avatars: Vec<LocalTestAvatarOutput>,
    pub(super) search: TextEdit,
    pub(super) deleting: String,
}

/// Only where VRChat's own folders can be found.
#[must_use]
pub fn available() -> bool {
    current_host_capabilities().vrchat_path_discovery.available
}

pub fn open(s: &mut State) {
    s.features.avatars.local = Some(Local { load: Load::Loading, ..Local::default() });
    s.backend.blocking(
        "app__local_test_avatars_list",
        |_| local_test_avatars::list().map_err(|error| error.to_string()),
        |s, result: Result<Vec<LocalTestAvatarOutput>, String>, _| {
            let Some(local) = &mut s.features.avatars.local else {
                return;
            };
            match result {
                Ok(avatars) => {
                    local.avatars = avatars;
                    local.load = Load::Ready;
                }
                Err(error) => local.load = Load::Failed(error),
            }
        },
    );
}

fn ask_delete(s: &mut State, file: &str, name: &str) {
    let file = file.to_owned();
    let confirm = Confirm::new(
        i18n::display_with("view.my_avatars.modal.delete_local_test_avatar", &[("value", name)]),
        i18n::display("view.my_avatars.modal.delete_local_test_avatar_description"),
        i18n::display("common.actions.delete"),
        move |s, _| delete(s, file.clone()),
    );
    s.ui.confirm = Some(confirm.danger());
}

fn delete(s: &mut State, file: String) {
    if let Some(local) = &mut s.features.avatars.local {
        local.deleting.clone_from(&file);
    }
    let name = file.clone();
    s.backend.blocking(
        "app__local_test_avatar_delete",
        move |_| local_test_avatars::delete(&name).map_err(|error| error.to_string()),
        move |s, result, _| {
            if let Some(local) = &mut s.features.avatars.local {
                local.deleting.clear();
                if result.is_ok() {
                    local.avatars.retain(|it| it.file_name != file);
                }
            }
            if let Err(error) = result {
                s.ui.toasts.error(format!(
                    "{}: {error}",
                    i18n::display("view.my_avatars.toast.failed_to_delete_local_test_avatar")
                ));
            }
        },
    );
}

fn line(k: &Kit, avatar: &LocalTestAvatarOutput, deleting: &str) -> El {
    let mut facts = format_bytes(avatar.size as f64);
    if let Some(at) = avatar.modified_at.as_deref().filter(|at| !at.is_empty()) {
        facts = format!("{facts} · {}", date_text(at));
    }
    let (file, name) = (avatar.file_name.clone(), avatar.name.clone());
    let button = if deleting == avatar.file_name {
        row().size(28.0, 28.0).center().child(Spinner::new().build(k))
    } else {
        IconButton::new(&icons::TRASH2)
            .variant(IconButtonVariant::GhostMuted)
            .label(i18n::display("common.actions.delete"))
            .help(i18n::display("common.actions.delete"))
            .disabled(!deleting.is_empty())
            .on_press(move |s: &mut State| ask_delete(s, &file, &name))
            .build(k)
            .key(format!("local-delete-{}", avatar.file_name))
    };
    row()
        .key(format!("local-{}", avatar.file_name))
        .w_full()
        .gap(8.0)
        .items_center()
        .py(6.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(avatar.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(facts).font(k.ty.small).color(k.c.text_muted)),
        )
        .child(button)
}

fn contents(k: &Kit, local: &Local) -> El {
    let hint = |title: &str, detail: &str| {
        col()
            .w_full()
            .h(160.0)
            .child(ui::empty(k, &icons::PERSON_STANDING, title, detail, None))
    };
    match &local.load {
        Load::Idle | Load::Loading => {
            return row().w_full().h(120.0).center().child(Spinner::new().build(k));
        }
        Load::Failed(error) => {
            return hint(
                &i18n::display("view.my_avatars.error.local_test_avatars_failed_to_load"),
                error,
            );
        }
        Load::Ready => {}
    }
    if local.avatars.is_empty() {
        return hint(
            &i18n::display("view.my_avatars.empty.no_local_test_avatars"),
            &i18n::display("view.my_avatars.empty.local_test_avatars_hint"),
        );
    }
    let query = local.search.text.trim().to_lowercase();
    let found: Vec<El> = local
        .avatars
        .iter()
        .filter(|it| it.name.to_lowercase().contains(&query))
        .map(|it| line(k, it, &local.deleting))
        .collect();
    let label = i18n::display("common.actions.search");
    let search = TextInput::new(&local.search)
        .label(label.clone())
        .placeholder(label)
        .leading_icon(&icons::SEARCH)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit {
            &mut s.features.avatars.local.get_or_insert_with(Local::default).search
        })
        .build(k)
        .key("local-search")
        .w_full();
    let list = if found.is_empty() {
        let none = i18n::display("view.my_avatars.empty.no_local_test_avatars_match_the_search");
        col().w_full().py(20.0).child(text(none).font(k.ty.ui).color(k.c.text_muted).wrap().w_full())
    } else {
        col().key("local-list").w_full().max_h(320.0).scroll(ScrollSpec::default()).children(found)
    };
    col().w_full().gap(8.0).child(search).child(list)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(local) = &s.features.avatars.local else {
        return;
    };
    let body = col().w_full().px(16.0).pb(16.0).child(contents(k, local));
    Dialog::new("local-test-avatars", i18n::display("view.my_avatars.label.local_test_avatars"))
        .open(true)
        .description(i18n::display("view.my_avatars.label.local_test_avatars_description"))
        .fit()
        .width(520.0)
        .child(body)
        .on_close(|s: &mut State| s.features.avatars.local = None)
        .build(k, layer);
}
