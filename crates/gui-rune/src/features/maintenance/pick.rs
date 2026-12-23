//! The shared file dialogs, for callers that only care about a choice made.

use std::path::PathBuf;

use rune::Tx;

use crate::features::desktop::{self, dialog_options};
use crate::state::State;

pub(super) fn open_file(
    tx: &mut Tx,
    start: &str,
    filter: (&str, &str),
    then: impl FnOnce(&mut State, PathBuf, &mut Tx) + Send + 'static,
) {
    let options = dialog_options(start, None, &[(filter.0, &[filter.1])]);
    desktop::pick_file(tx, options, move |s, path, tx| {
        if let Some(path) = path {
            then(s, path, tx);
        }
    });
}

pub(super) fn save_file(
    tx: &mut Tx,
    start: &str,
    name: &str,
    filter: (&str, &str),
    then: impl FnOnce(&mut State, PathBuf, &mut Tx) + Send + 'static,
) {
    let options = dialog_options(start, Some(name), &[(filter.0, &[filter.1])]);
    desktop::save_file(tx, options, move |s, path, tx| {
        if let Some(path) = path {
            then(s, path, tx);
        }
    });
}

pub(super) fn open_folder(
    tx: &mut Tx,
    start: &str,
    then: impl FnOnce(&mut State, PathBuf, &mut Tx) + Send + 'static,
) {
    let options = dialog_options(start, None, &[]);
    desktop::pick_folder(tx, options, move |s, path, tx| {
        if let Some(path) = path {
            then(s, path, tx);
        }
    });
}
