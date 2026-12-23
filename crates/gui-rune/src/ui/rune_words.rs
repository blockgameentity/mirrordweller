//! Names what Rune and its kit put on screen themselves (field menus, close
//! and clear buttons, search fields) in the app's language.

use rune::Label;

use crate::i18n::{display, t};

/// The app's word for one of Rune's labels; `None` keeps Rune's English.
pub fn words(label: Label<'_>) -> Option<String> {
    let key = match label {
        Label::Cut => "nativeShell.menu.edit.cut",
        Label::Copy => "nativeShell.menu.edit.copy",
        Label::Paste => "nativeShell.menu.edit.paste",
        Label::SelectAll => "nativeShell.menu.edit.selectAll",
        Label::Undo => "nativeShell.menu.edit.undo",
        Label::Redo => "nativeShell.menu.edit.redo",
        Label::Minimize => "nativeShell.menu.window.minimize",
        Label::Maximize => "nativeShell.menu.window.maximize",
        Label::Close => "common.actions.close",
        Label::Clear => "common.actions.clear",
        Label::OpenLink => "common.actions.open_link",
        Label::CopyLink => return Some(t("ui.kit.copy_link", "Copy link")),
        Label::CopyImage => return Some(t("ui.kit.copy_image", "Copy image")),
        Label::CopyImageAddress => return Some(t("ui.kit.copy_image_address", "Copy image address")),
        Label::SaveImageAs => return Some(t("ui.kit.save_image", "Save image as…")),
        Label::Restore => return Some(t("ui.kit.restore", "Restore")),
        Label::LearnSpelling => return Some(t("ui.kit.learn_spelling", "Add to dictionary")),
        Label::NoGuesses => return Some(t("ui.kit.no_guesses", "No suggestions")),
        Label::Spellcheck => return Some(t("ui.kit.spellcheck", "Spellcheck")),
        Label::SpellcheckLanguages => {
            return Some(t("ui.kit.spellcheck_languages", "Spellcheck languages"));
        }
        Label::ZoomIn => return Some(t("ui.gallery.zoom_in", "Zoom in")),
        Label::ZoomOut => return Some(t("ui.gallery.zoom_out", "Zoom out")),
        Label::ZoomToFit => return Some(t("ui.kit.zoom_fit", "Zoom to fit")),
        Label::Loading => return Some(t("ui.shell.loading", "Loading")),
        Label::Search(Some(name)) if !name.is_empty() => {
            return Some(t("ui.kit.search_named", "Search {name}").replace("{name}", name));
        }
        Label::Search(_) => "common.actions.search",
        _ => return None,
    };
    Some(display(key))
}
