//! Picking a template, with an optional picture, for something about to be sent.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use rune::{FileDialogOptions, Tx};

use crate::i18n;
use crate::state::State;

use super::common;
use super::templates::{self, List, MessageKind, Owner};

/// What was chosen.
#[derive(Debug, Clone)]
pub(crate) struct Picked {
    pub slot: i32,
    /// The picture as base64, or empty.
    pub image: String,
}

pub(crate) type Use = Arc<dyn Fn(&mut State, Picked, &mut Tx) + Send + Sync>;

#[derive(Clone)]
pub(super) struct Compose {
    pub list: List,
    pub target: String,
    pub with_image: bool,
    pub selected: Option<i32>,
    pub image: Option<PathBuf>,
    pub sending: bool,
    pub error: String,
    on_use: Use,
}

impl fmt::Debug for Compose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Compose").field("selected", &self.selected).finish_non_exhaustive()
    }
}

/// The picker as a snapshot shows it, with `list` already read.
pub(super) fn filled(list: List, target: &str) -> Compose {
    Compose {
        list,
        target: target.to_owned(),
        with_image: true,
        selected: Some(1),
        image: None,
        sending: false,
        error: String::new(),
        on_use: Arc::new(|_, _, _| {}),
    }
}

pub(super) fn open(
    s: &mut State,
    kind: MessageKind,
    target: &str,
    with_image: bool,
    on_use: Use,
    _tx: &mut Tx,
) {
    s.features.invites.compose = Some(Compose {
        list: List::default(),
        target: target.to_owned(),
        with_image,
        selected: None,
        image: None,
        sending: false,
        error: String::new(),
        on_use,
    });
    templates::load(s, Owner::Compose, kind);
}

pub(super) fn attach(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: i18n::display("dialog.invite_message.attach_image"),
        ..FileDialogOptions::default()
    }
    .filter(&crate::i18n::t("ui.shell.filter_images", "Images"), &["png", "jpg", "jpeg", "gif", "webp"]);
    tx.pick_file(options, |s: &mut State, result, _tx| {
        let Some(compose) = s.features.invites.compose.as_mut() else { return };
        match result {
            Ok(Some(file)) => {
                compose.image = file.path().map(std::path::Path::to_path_buf);
                compose.error.clear();
            }
            Ok(None) => {}
            Err(_) => compose.error = i18n::display("message.image.error.failed_to_read_image"),
        }
    });
}

pub(super) fn send(s: &mut State, tx: &mut Tx) {
    let Some(compose) = s.features.invites.compose.as_mut() else { return };
    let Some(slot) = compose.selected else { return };
    let Some(row) = compose.list.row(slot) else { return };
    if compose.sending {
        return;
    }
    if compose.list.kind.needs_text() && row.message.trim().is_empty() {
        compose.error = i18n::display("dialog.invite_message.error.message_required");
        return;
    }
    compose.sending = true;
    compose.error.clear();
    let generation = compose.list.generation;
    let Some(path) = compose.image.clone() else {
        let on_use = Arc::clone(&compose.on_use);
        on_use(s, Picked { slot, image: String::new() }, tx);
        return;
    };
    s.backend.blocking(
        "read_invite_image",
        move |_host| common::read_image(&path),
        move |s, result, tx| {
            let Some(compose) = s.features.invites.compose.as_mut() else { return };
            if compose.list.generation != generation {
                return;
            }
            match result {
                Ok(image) => {
                    let on_use = Arc::clone(&compose.on_use);
                    on_use(s, Picked { slot, image }, tx);
                }
                Err(error) => finished(s, Err(error)),
            }
        },
    );
}

pub(super) fn finished(s: &mut State, result: Result<(), String>) {
    match result {
        Ok(()) => s.features.invites.compose = None,
        Err(error) => match s.features.invites.compose.as_mut() {
            Some(compose) => {
                compose.sending = false;
                compose.error = error;
            }
            None => s.ui.toasts.error(error),
        },
    }
}
