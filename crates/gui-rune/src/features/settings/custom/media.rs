//! Screenshot metadata, the folder for user content, and the saved prints.

use rune::{El, FileDialogOptions, Tx};
use rune_kit::{Button, ButtonVariant, Kit};

use crate::features::settings::{rows, save};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::ui::{self, Confirm};

const FOLDER: &str = "userGeneratedContentPath";

fn words(key: &str) -> String {
    i18n::display(&format!("view.settings.advanced.advanced.{key}"))
}

fn ask_delete_metadata(s: &mut State, _tx: &mut Tx) {
    s.ui.confirm = Some(
        Confirm::new(
            words("delete_all_screenshot_metadata.button"),
            words("delete_all_screenshot_metadata.ask"),
            words("delete_all_screenshot_metadata.confirm_yes"),
            |s: &mut State, _tx| delete_metadata(s),
        )
        .danger(),
    );
}

fn delete_metadata(s: &mut State) {
    s.backend.blocking(
        "appDeleteAllScreenshotMetadata",
        |host| host.screenshots().delete_all_metadata().map_err(|error| error.to_string()),
        |s, result, _tx| match result {
            Ok(_) => s.ui.toasts.success(i18n::display(
                "view.settings.success.screenshot_metadata_removed",
            )),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Offered when cropping is switched on: crop what was saved before.
pub fn ask_crop_existing(s: &mut State) {
    s.ui.confirm = Some(Confirm::new(
        i18n::display("view.settings.modal.crop_existing_prints"),
        i18n::display("view.settings.modal.crop_already_saved_instance_prints_in_the_config"),
        i18n::display("view.settings.modal.crop_prints"),
        |s: &mut State, _tx| crop_existing(s),
    ));
}

fn crop_existing(s: &mut State) {
    let configured = s.features.settings.prefs.str(FOLDER);
    s.backend.blocking(
        "appCropAllPrints",
        move |host| {
            let folder =
                vrcx_0_host_desktop::vrchat_paths::ugc_photo_location(Some(configured));
            host.media().crop_all_prints(&folder).map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(i18n::display(
                "view.settings.label.existing_saved_prints_cropped",
            )),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn open_folder(s: &mut State, _tx: &mut Tx) {
    let configured = s.features.settings.prefs.str(FOLDER);
    s.backend.blocking(
        "appOpenUgcPhotosFolder",
        move |host| {
            if !configured.is_empty() {
                host.ensure_host_read_allowed(&configured).map_err(|error| error.to_string())?;
            }
            let path = Some(configured).filter(|path| !path.is_empty());
            vrcx_0_host_desktop::shell_actions::open_ugc_photos_folder(path)
                .map(drop)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

fn choose_folder(s: &mut State, tx: &mut Tx) {
    let current = std::path::PathBuf::from(s.features.settings.prefs.str(FOLDER));
    let directory = current
        .is_dir()
        .then(|| current.clone())
        .or_else(|| current.parent().filter(|parent| parent.is_dir()).map(Into::into));
    let options = FileDialogOptions {
        title: words("user_content.set_folder"),
        directory,
        ..FileDialogOptions::default()
    };
    tx.open_folder(options, |s: &mut State, result, _tx| match result {
        Ok(Some(path)) => use_folder(s, path),
        Ok(None) => {}
        Err(error) => s.ui.toasts.error(error.0),
    });
}

/// Lets the host read and write the chosen folder, then remembers it.
fn use_folder(s: &mut State, path: std::path::PathBuf) {
    s.backend.blocking(
        "appOpenFolderSelectorDialog",
        move |host| {
            host.register_host_file_access(&path);
            Ok::<_, String>(path.to_string_lossy().into_owned())
        },
        |s, result, _tx| match result {
            Ok(path) => save::save(s, FOLDER, path),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    if entry.id != "media.screenshots.delete-metadata" {
        return None;
    }
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let button = Button::new(label.clone())
        .variant(ButtonVariant::Danger)
        .on_press_tx(ask_delete_metadata)
        .build(k)
        .key("delete-metadata");
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), button))
}

/// The user content folder, which has buttons and no single setting.
#[must_use]
pub fn folder_card(s: &State, k: &Kit) -> El {
    let mut buttons = rune::row()
        .w_full()
        .px(12.0)
        .gap(8.0)
        .flex_wrap()
        .child(rows::button(k, "ugc-open", &words("user_content.folder"), open_folder))
        .child(rows::button(k, "ugc-set", &words("user_content.set_folder"), choose_folder));
    let folder = s.features.settings.prefs.str(FOLDER);
    let mut children = vec![rows::note(k, &words("user_content.description")).px(12.0)];
    if !folder.is_empty() {
        buttons = buttons.child(rows::button(
            k,
            "ugc-reset",
            &words("user_content.reset_override"),
            |s, _tx| save::save(s, FOLDER, String::new()),
        ));
        children.push(rows::note(k, &folder).px(12.0));
    }
    children.push(buttons);
    ui::section(k, &words("user_content.header"), children)
}
