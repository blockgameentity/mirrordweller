//! Reading old VRChat log files into the game log.

use rune::{El, FileDialogOptions, Tx, col, row, text};
use rune_kit::{Checkbox, Kit, Spinner};
use vrcx_0_application_game::{GameLogImportConsent, GameLogImportFile, GameLogImportFileStatus};

use super::{Open, dialog};
use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;

const PREFIX: &str = "view.settings.advanced.advanced_ui.import_recovery.game_log";

#[derive(Debug, Clone, Default)]
pub struct Data {
    files: Vec<GameLogImportFile>,
    unverified: bool,
    mismatch: bool,
    running: bool,
    done: bool,
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.advanced.import
}

fn words(key: &str) -> String {
    i18n::display(&format!("{PREFIX}.{key}"))
}

fn failed(s: &mut State, error: &str) {
    s.ui.toasts.error(i18n::labelled(words("failed"), error));
}

/// Asks for log files and looks at what each holds.
pub fn choose(_s: &mut State, tx: &mut Tx) {
    let logs = vrcx_0_host_desktop::vrchat_paths::vrchat_app_data();
    let options = FileDialogOptions {
        title: words("select"),
        directory: Some(logs).filter(|path| path.is_dir()),
        ..FileDialogOptions::default()
    }
    .filter("VRChat log", &["txt"]);
    tx.open_files(options, |s: &mut State, result, _tx| match result {
        Ok(Some(paths)) if !paths.is_empty() => inspect(s, paths),
        Ok(_) => {}
        Err(error) => failed(s, &error.0),
    });
}

fn inspect(s: &mut State, picked: Vec<std::path::PathBuf>) {
    let paths: Vec<String> =
        picked.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    s.backend.blocking(
        "appGameLogImportSelectFiles",
        move |host| {
            for path in &picked {
                host.register_host_file_access(path);
            }
            let running = host.is_game_running();
            let files = host.local_data().game_log_import_inspect(paths, running);
            files.map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(files) => {
                *data(s) = Data { files, ..Data::default() };
                s.features.settings.custom.open = Open::GameLogImport;
            }
            Err(error) => failed(s, &error),
        },
    );
}

fn import(s: &mut State, _tx: &mut Tx) {
    let data = data(s);
    if data.running {
        return;
    }
    data.running = true;
    let paths: Vec<String> = data.files.iter().map(|file| file.path.clone()).collect();
    let consent = GameLogImportConsent {
        unverified_account: data.unverified,
        account_mismatch: data.mismatch,
    };
    s.backend.blocking(
        "appGameLogImport",
        move |host| {
            for path in &paths {
                host.ensure_host_read_allowed(path).map_err(|error| error.to_string())?;
            }
            let running = host.is_game_running();
            let files = host.local_data().game_log_import(paths, consent, running);
            files.map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            self::data(s).running = false;
            match result {
                Ok(files) => {
                    let data = self::data(s);
                    data.files = files;
                    data.done = true;
                }
                Err(error) => failed(s, &error),
            }
        },
    );
}

fn importable(data: &Data) -> bool {
    data.files.iter().any(|file| match file.status {
        GameLogImportFileStatus::Ready => true,
        GameLogImportFileStatus::AccountUnverified => data.unverified,
        GameLogImportFileStatus::AccountMismatch => data.mismatch,
        _ => false,
    })
}

/// What happened to a file, or what would.
fn state_words(file: &GameLogImportFile, done: bool) -> String {
    if file.imported {
        if file.inserted_count == 0 {
            return words("nothing_new");
        }
        let count = file.inserted_count.to_string();
        return i18n::display_with(&format!("{PREFIX}.inserted"), &[("count", &count)]);
    }
    words(match file.status {
        GameLogImportFileStatus::Ready => "status_ready",
        GameLogImportFileStatus::AccountUnverified if done => "status_account_unverified_skipped",
        GameLogImportFileStatus::AccountUnverified => "status_account_unverified",
        GameLogImportFileStatus::AccountMismatch if done => "status_account_mismatch_skipped",
        GameLogImportFileStatus::AccountMismatch => "status_account_mismatch",
        GameLogImportFileStatus::LiveFile => "status_live_file",
        GameLogImportFileStatus::Unreadable => "status_unreadable",
    })
}

fn consent(
    k: &Kit,
    key: &str,
    warning: &str,
    label: &str,
    on: bool,
    set: fn(&mut Data, bool),
) -> [El; 2] {
    let label = words(label);
    let check = Checkbox::new(on)
        .label(label)
        .on_toggle(move |s: &mut State| set(data(s), !on))
        .build(k)
        .key(key.to_owned());
    [rows::note(k, &words(warning)), check]
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.advanced.import;
    let has = |status| data.files.iter().any(|file| file.status == status);
    let mut body = vec![rows::note(k, &words("integrity_notice"))];
    if !data.done {
        body.push(rows::note(k, &words("backup_notice")));
        body.push(row().w_full().child(rows::button(
            k,
            "import-backup",
            &words("open_backup"),
            |s, _tx| {
                s.features.settings.custom.open = Open::None;
                s.ui.open = Some("maintenance:profile-backup".into());
            },
        )));
    }
    let files = data.files.iter().map(|file| {
        row()
            .key(format!("log:{}", file.path))
            .w_full()
            .gap(12.0)
            .child(
                text(file.file_name.clone())
                    .font(k.ty.small)
                    .color(k.c.text_base)
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(text(state_words(file, data.done)).font(k.ty.small).color(k.c.text_muted))
    });
    body.push(
        col()
            .key("import-files")
            .w_full()
            .max_h(220.0)
            .gap(4.0)
            .scroll(rune::ScrollSpec::default())
            .children(files),
    );
    if !data.done && has(GameLogImportFileStatus::AccountUnverified) {
        body.extend(consent(
            k,
            "consent-unverified",
            "unverified_warning",
            "confirm_unverified",
            data.unverified,
            |data, on| data.unverified = on,
        ));
    }
    if !data.done && has(GameLogImportFileStatus::AccountMismatch) {
        body.extend(consent(
            k,
            "consent-mismatch",
            "mismatch_warning",
            "confirm_mismatch",
            data.mismatch,
            |data, on| data.mismatch = on,
        ));
    }
    if data.done && data.files.iter().any(|file| file.inserted_count > 0) {
        body.push(rows::note(k, &words("done_hint")));
    }
    let close = |s: &mut State, _tx: &mut Tx| s.features.settings.custom.open = Open::None;
    let mut buttons = row().w_full().gap(8.0).child(rune::spacer());
    if data.done {
        buttons = buttons.child(rows::primary(k, "import-done", &words("done"), close));
    } else if data.running {
        buttons = buttons.child(Spinner::new().build(k));
    } else {
        let cancel = i18n::display("confirm.cancel_button");
        buttons = buttons.child(rows::button(k, "import-cancel", &cancel, close));
        if importable(data) {
            buttons = buttons.child(rows::primary(k, "import-run", &words("import"), import));
        }
    }
    body.push(buttons);
    dialog(k, layer, "settings-import", words("dialog_title"), 520.0, body);
}
