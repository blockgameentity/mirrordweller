//! Native file dialogs, landing on a closure.
//!
//! Cancelling lands `None` (or an empty list); a dialog that cannot open says why
//! in a toast and lands the same.

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, Tx};

use crate::state::State;

/// Options that start in `start` (or its folder), suggest `name` and offer `filters`.
#[must_use]
pub fn dialog_options(
    start: &str,
    name: Option<&str>,
    filters: &[(&str, &[&str])],
) -> FileDialogOptions {
    let start = Path::new(start);
    let directory = if start.is_dir() {
        Some(start.to_path_buf())
    } else {
        start.parent().filter(|parent| parent.is_dir()).map(Path::to_path_buf)
    };
    let name = name.filter(|name| !name.trim().is_empty()).map(str::to_owned);
    filters.iter().fold(
        FileDialogOptions { directory, file_name: name, ..FileDialogOptions::default() },
        |options, (label, extensions)| options.filter(*label, extensions),
    )
}

/// Asks for an existing file.
pub fn pick_file(
    tx: &mut Tx,
    options: FileDialogOptions,
    land: impl FnOnce(&mut State, Option<PathBuf>, &mut Tx) + Send + 'static,
) {
    tx.open_file(options, move |s: &mut State, result, tx| {
        let path = shown(s, result);
        land(s, path, tx);
    });
}

/// Asks for any number of existing files.
pub fn pick_files(
    tx: &mut Tx,
    options: FileDialogOptions,
    land: impl FnOnce(&mut State, Vec<PathBuf>, &mut Tx) + Send + 'static,
) {
    tx.open_files(options, move |s: &mut State, result, tx| {
        let paths = shown(s, result).unwrap_or_default();
        land(s, paths, tx);
    });
}

/// Asks for an existing folder.
pub fn pick_folder(
    tx: &mut Tx,
    options: FileDialogOptions,
    land: impl FnOnce(&mut State, Option<PathBuf>, &mut Tx) + Send + 'static,
) {
    tx.open_folder(options, move |s: &mut State, result, tx| {
        let path = shown(s, result);
        land(s, path, tx);
    });
}

/// Asks for a file to write. The answer carries the extension of the first filter,
/// whatever was typed.
pub fn save_file(
    tx: &mut Tx,
    options: FileDialogOptions,
    land: impl FnOnce(&mut State, Option<PathBuf>, &mut Tx) + Send + 'static,
) {
    let extension = options
        .filters
        .first()
        .and_then(|(_, extensions)| extensions.first())
        .filter(|extension| *extension != "*")
        .cloned();
    tx.save_file(options, move |s: &mut State, result, tx| {
        let path = shown(s, result).map(|path| with_extension(path, extension.as_deref()));
        land(s, path, tx);
    });
}

fn shown<T>(s: &mut State, result: Result<Option<T>, rune::FileDialogError>) -> Option<T> {
    result.unwrap_or_else(|error| {
        s.ui.toasts.error(error.to_string());
        None
    })
}

fn with_extension(mut path: PathBuf, extension: Option<&str>) -> PathBuf {
    if let Some(extension) = extension {
        if path.extension().and_then(|value| value.to_str()) != Some(extension) {
            path.set_extension(extension);
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_name_gets_the_filters_extension() {
        let path = |name: &str| with_extension(name.into(), Some("vrcx0backup"));
        assert_eq!(path("Mine.zip"), PathBuf::from("Mine.vrcx0backup"));
        assert_eq!(path("Mine.vrcx0backup"), PathBuf::from("Mine.vrcx0backup"));
    }

    #[test]
    fn a_missing_start_folder_is_left_to_the_dialog() {
        let options = dialog_options("/no/such/place", Some(" "), &[("JSON", &["json"])]);
        assert_eq!(options.directory, None);
        assert_eq!(options.file_name, None);
        assert_eq!(options.filters.len(), 1);
    }
}
