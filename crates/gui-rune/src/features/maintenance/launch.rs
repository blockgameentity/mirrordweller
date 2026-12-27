//! The VRChat launch options dialog.

use rune::{El, TextEdit, Tx, row};
use rune_kit::{ButtonVariant, Kit, TextArea, TextInput};
use vrcx_0_host_desktop::host_capabilities::HostCapability;

use super::common::{self, Frame, button, words};
use super::pick;
use crate::state::State;

const ARGUMENTS: &str = "launchArguments";
const OVERRIDE: &str = "vrcLaunchPathOverride";

/// The arguments people ask for most, each one press away.
const COMMON: [&str; 4] =
    ["--fps=144", "--enable-debug-gui", "--enable-sdk-log-levels", "--enable-udon-debug-logging"];

#[derive(Debug, Clone, Default)]
pub(super) struct Launch {
    pub arguments: TextEdit,
    pub path: TextEdit,
    pub loading: bool,
    pub saving: bool,
}

fn data(s: &mut State) -> &mut Launch {
    &mut s.features.maintenance.launch
}

pub(super) fn load(s: &mut State) {
    if s.backend.is_online() && !super::registry::gate(s, HostCapability::GameLaunch) {
        return;
    }
    *data(s) = Launch {
        loading: true,
        ..Launch::default()
    };
    s.backend.blocking(
        "appConfigListValues",
        |host| common::read_config(host, [ARGUMENTS, OVERRIDE]),
        |s, result, _tx| {
            data(s).loading = false;
            match result {
                Ok([arguments, path]) => {
                    // Older versions stored the word "null" for no override.
                    if path.as_deref() == Some("null") {
                        write(s, vec![(OVERRIDE, String::new())], false);
                    }
                    let path = path.filter(|path| path != "null").unwrap_or_default();
                    data(s).arguments = TextEdit::new(arguments.unwrap_or_default());
                    data(s).path = TextEdit::new(path);
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{} {error}",
                    words("host.system_dialogs.toast.failed_to_load_launch_options")
                )),
            }
        },
    );
}

/// The arguments on one line, or why the path cannot be used.
pub(super) fn cleaned(arguments: &str, path: &str) -> Result<(String, String), String> {
    let arguments = arguments.split_whitespace().collect::<Vec<_>>().join(" ");
    let path = path.trim();
    let lower = path.to_lowercase();
    if lower.ends_with(".exe") && !lower.ends_with("launch.exe") {
        return Err(words("message.launch.invalid_path"));
    }
    Ok((arguments, path.to_owned()))
}

fn save(s: &mut State, _tx: &mut Tx) {
    let form = data(s);
    if form.saving || form.loading {
        return;
    }
    match cleaned(&form.arguments.text, &form.path.text) {
        Ok((arguments, path)) => {
            form.saving = true;
            write(s, vec![(ARGUMENTS, arguments), (OVERRIDE, path)], true);
        }
        Err(error) => s.ui.toasts.error(error),
    }
}

fn write(s: &mut State, values: Vec<(&'static str, String)>, close: bool) {
    s.backend.blocking(
        "appConfigSetValues",
        move |host| common::write_config(host, values),
        move |s, result, _tx| {
            data(s).saving = false;
            match result {
                Ok(_) if close => {
                    s.ui.toasts
                        .success(words("dialog.system.success.updated_launch_options"));
                    super::close(s);
                }
                Ok(_) => {}
                Err(error) => s.ui.toasts.error(format!(
                    "{} {error}",
                    words("host.system_dialogs.toast.failed_to_save_launch_options")
                )),
            }
        },
    );
}

/// Puts `argument` at the end, or takes it out when it is there.
fn toggled(arguments: &str, argument: &str) -> String {
    let mut words: Vec<&str> = arguments.split_whitespace().collect();
    let before = words.len();
    words.retain(|word| *word != argument);
    if words.len() == before {
        words.push(argument);
    }
    words.join(" ")
}

fn browse(s: &mut State, tx: &mut Tx) {
    let start = data(s).path.text.clone();
    pick::open_file(tx, &start, ("launch.exe", "exe"), |s, path, _tx| {
        data(s).path = TextEdit::new(path.to_string_lossy());
    });
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.launch;
    let mut body = Vec::new();
    if data.loading {
        body.push(common::loading(k));
    } else {
        body.push(
            TextArea::new(&data.arguments)
                .label(words("dialog.launch_options.header"))
                .placeholder("e.g. --fps=144 --enable-sdk-log-levels")
                .rows(4)
                .width(None)
                .on_edit(|s: &mut State| &mut s.features.maintenance.launch.arguments)
                .build(k)
                .key("launch-arguments"),
        );
        body.push(row().w_full().gap(6.0).flex_wrap().children(COMMON.map(|argument| {
            let on = data.arguments.text.split_whitespace().any(|word| word == argument);
            crate::ui::chip(k, argument, argument, on, move |s, _tx| {
                let text = toggled(&self::data(s).arguments.text, argument);
                self::data(s).arguments = TextEdit::new(text);
            })
        })));
        let path = TextInput::new(&data.path)
                .label(words("dialog.launch_options.path_override"))
                .placeholder(
                    r"C:\Program Files (x86)\Steam\steamapps\common\VRChat\launch.exe",
                )
                .width(None)
                .on_edit(|s: &mut State| &mut s.features.maintenance.launch.path)
                .build(k)
                .key("launch-path");
        body.push(common::path_field(
            k,
            &words("dialog.launch_options.path_override"),
            path,
            "launch-browse",
            browse,
        ));
    }
    let mut footer = vec![
        common::link(
            k,
            "launch-docs",
            &words("dialog.launch_options.vrchat_docs"),
            "https://docs.vrchat.com/docs/launch-options",
        ),
        common::link(
            k,
            "launch-unity",
            &words("dialog.launch_options.unity_manual"),
            "https://docs.unity3d.com/Manual/CommandLineArguments.html",
        ),
    ];
    if !data.loading && !data.saving {
        footer.push(button(
            k,
            "launch-save",
            &words("dialog.launch_options.save"),
            ButtonVariant::Contrast,
            save,
        ));
    }
    Frame {
        name: "launch-options",
        title: words("dialog.launch_options.header"),
        detail: Some(words("dialog.launch_options.description")),
        width: 560.0,
        body,
        footer,
        close: Some(&common::closes),
    }
    .build(k, layer);
}
