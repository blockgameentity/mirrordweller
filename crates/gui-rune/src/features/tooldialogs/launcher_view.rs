//! The app launcher dialog: the apps on the left, the chosen one on the right.

use rune::{El, TextEdit, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, SegmentedControl, TextField};
use vrcx_0_host_desktop::auto_launch::{
    AppLauncherEntry, AppLauncherEntryKind, AppLauncherRunPolicy, AppLauncherScope,
    AppLauncherStopPolicy,
};

use super::frame::{self, Frame, button, button_if, note, warning, with, words};
use super::launcher::{self, Draft, Launcher, Run};
use super::launcher_list::{SCOPES, list};
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

fn run_error(run: &Run) -> Option<String> {
    if run.status != "failed" {
        return None;
    }
    let code = run.os_error_code.map(|code| code.to_string()).unwrap_or_default();
    let key = match run.os_error_code {
        Some(740) => "dialog.app_launcher.run_error_elevation_required",
        Some(1223) => "dialog.app_launcher.run_error_elevation_cancelled",
        _ => "dialog.app_launcher.run_error_failed",
    };
    Some(with(key, &[("code", &code)]))
}

/// A choice between a few values, saved as soon as it is made.
fn choice<T: Copy + PartialEq + 'static>(
    k: &Kit,
    key: &str,
    label: &str,
    options: Vec<(T, String)>,
    current: &T,
    pick: impl Fn(&mut AppLauncherEntry, T) + Clone + 'static,
) -> El
{
    let labels: Vec<String> = options.iter().map(|(_, shown)| shown.clone()).collect();
    let selected = options.iter().position(|(value, _)| value == current);
    let control = SegmentedControl::new(&labels, selected)
        .label(label.to_owned())
        .width(None)
        .on_pick(move |s: &mut State, index, _tx| {
            if let Some((value, _)) = options.get(index) {
                launcher::set(s, |entry| pick(entry, *value));
            }
        })
        .build(k)
        .key(key.to_owned());
    frame::field(k, label, control)
}

fn typed(
    k: &Kit,
    key: &str,
    label: &str,
    edit: &TextEdit,
    pick: fn(&mut Draft) -> &mut TextEdit,
) -> El {
    TextField::new(label.to_owned(), edit)
        .on_edit(move |s: &mut State| {
            let data = &mut s.features.tooldialogs.launcher;
            match data.draft.as_mut() {
                Some(draft) => pick(draft),
                None => &mut data.spare,
            }
        })
        .on_submit(|s: &mut State, _tx| launcher::commit(s))
        .on_blur(|s: &mut State, _tx| launcher::commit(s))
        .build(k)
        .key(key.to_owned())
}

fn editor(k: &Kit, data: &Launcher) -> El {
    let Some(current) = &data.draft else {
        return col()
            .w_full()
            .gap(4.0)
            .child(
                text(words("empty_state.app_launcher_selection_title")).font(k.ty.ui_medium).color(k.c.text_base),
            )
            .child(note(k, words("empty_state.app_launcher_selection_description")));
    };
    let entry = &current.entry;
    let saving = data.saving;
    let steam = entry.kind == AppLauncherEntryKind::SteamApp;
    let mut form = col().w_full().gap(10.0);
    if let Some(run) = data.snapshot.run(&entry.id) {
        if let Some(error) = run_error(run) {
            form = form.child(warning(k, error));
            if let Some(detail) = &run.error {
                form = form.child(note(k, detail.clone()));
            }
        }
    }
    form = form.child(typed(
        k,
        "launcher-name",
        &words("dialog.app_launcher.name"),
        &current.name,
        |draft| &mut draft.name,
    ));
    if current.name.text.trim().is_empty() {
        form = form.child(warning(k, words("dialog.app_launcher.name_required")));
    }

    let choose = words("dialog.app_launcher.choose_target");
    form = form.child(frame::field(
        k,
        &words(if steam {
            "dialog.app_launcher.steam_app_id"
        } else {
            "dialog.app_launcher.target"
        }),
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                text(entry.target.clone())
                    .font(k.ty.mono)
                    .color(k.c.text_muted)
                    .wrap()
                    .grow(1.0)
                    .shrink()
                    .w(0.0),
            )
            .child(
                IconButton::new(&icons::FOLDER_OPEN)
                    .variant(rune_kit::IconButtonVariant::GhostMuted)
                    .label(choose.clone())
                    .help(choose)
                    .on_press_tx(launcher::browse)
                    .build(k)
                    .key("launcher-browse"),
            ),
    ));

    let scopes: Vec<(AppLauncherScope, String)> =
        SCOPES.iter().map(|(value, key)| (*value, words(key))).collect();
    form = form.child(choice(
        k,
        "launcher-scope",
        &words("dialog.app_launcher.scope"),
        scopes,
        &entry.scope,
        |entry, value| entry.scope = value,
    ));
    form = form.child(run_policy(k, entry));
    form = form.child(stop_policy(k, entry));

    if cfg!(windows) && !steam {
        let admin = words("dialog.app_launcher.run_as_administrator");
        form = form.child(frame::line(
            k,
            &admin,
            Some(&words("dialog.app_launcher.run_as_administrator_description")),
            frame::switch(
                k,
                "launcher-admin",
                &admin,
                entry.run_as_administrator,
                true,
                |s, _tx| {
                    launcher::set(s, |entry| {
                        entry.run_as_administrator = !entry.run_as_administrator;
                    });
                },
            ),
        ));
    }
    form = form.child(typed(
        k,
        "launcher-delay",
        &words("dialog.app_launcher.delay_seconds"),
        &current.delay,
        |draft| &mut draft.delay,
    ));
    if !steam {
        form = form.child(typed(
            k,
            "launcher-args",
            &words("dialog.app_launcher.args"),
            &current.args,
            |draft| &mut draft.args,
        ));
    }

    let dirty = data
        .snapshot
        .entries
        .iter()
        .find(|saved| saved.id == entry.id)
        .is_some_and(|saved| current.built() != *saved);
    form.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(
                Button::new(words("dialog.app_launcher.remove_app"))
                    .variant(ButtonVariant::Danger)
                    .on_press_tx(launcher::ask_remove)
                    .build(k)
                    .key("launcher-remove"),
            )
            .child(spacer())
            .children(dirty.then(|| {
                button_if(
                    k,
                    "launcher-save",
                    &crate::i18n::t("ui.tooldialogs.save_changes", "Save changes"),
                    ButtonVariant::Contrast,
                    !saving && !current.name.text.trim().is_empty(),
                    |s, _tx| launcher::commit(s),
                )
            })),
    )
}

fn run_policy(k: &Kit, entry: &AppLauncherEntry) -> El {
    let options = vec![
        (false, words("dialog.app_launcher.run_policy_short_always")),
        (true, words("dialog.app_launcher.run_policy_short_skipIfRunning")),
    ];
    let skip = entry.run_policy == AppLauncherRunPolicy::SkipIfRunning;
    choice(
        k,
        "launcher-run",
        &words("dialog.app_launcher.run"),
        options,
        &skip,
        |entry, skip| {
            entry.run_policy = if skip {
                AppLauncherRunPolicy::SkipIfRunning
            } else {
                AppLauncherRunPolicy::Always
            };
        },
    )
}

/// Steam and elevated apps cannot be closed, so the choice gives way to why.
fn stop_policy(k: &Kit, entry: &AppLauncherEntry) -> El {
    let label = words("dialog.app_launcher.stop");
    let locked = if entry.kind == AppLauncherEntryKind::SteamApp {
        Some("dialog.app_launcher.stop_locked_steam")
    } else if entry.run_as_administrator {
        Some("dialog.app_launcher.stop_locked_admin")
    } else {
        None
    };
    if let Some(reason) = locked {
        return frame::field(k, &label, note(k, words(reason)));
    }
    let options = vec![
        (false, words("dialog.app_launcher.stop_policy_short_keepRunning")),
        (true, words("dialog.app_launcher.stop_policy_short_closeByVrcx")),
    ];
    let close = entry.stop_policy == AppLauncherStopPolicy::CloseByVrcx;
    choice(k, "launcher-stop", &label, options, &close, |entry, close| {
        entry.stop_policy = if close {
            AppLauncherStopPolicy::CloseByVrcx
        } else {
            AppLauncherStopPolicy::KeepRunning
        };
    })
}

fn add_button(k: &Kit) -> El {
    Button::new(words("dialog.app_launcher.add_app"))
        .icon(&icons::PLUS)
        .variant(ButtonVariant::Neutral)
        .on_press_tx(launcher::add)
        .build(k)
        .key("launcher-add")
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.launcher;
    let body = match &data.load {
        Load::Failed(error) => vec![
            warning(k, error.clone()),
            frame::actions([button(
                k,
                "launcher-retry",
                &words("common.action.retry"),
                ButtonVariant::Neutral,
                |s, _tx| launcher::load(s),
            )]),
        ],
        Load::Idle | Load::Loading => vec![frame::waiting(k, 200.0)],
        Load::Ready => {
            let enabled = data.snapshot.enabled;
            let none = data.snapshot.entries.is_empty();
            let label = words("dialog.app_launcher.global_enabled");
            vec![
                row()
                    .w_full()
                    .flex_wrap()
                    .gap(8.0)
                    .items_center()
                    .child(frame::switch(
                        k,
                        "launcher-enabled",
                        &label,
                        enabled,
                        true,
                        move |s, _tx| launcher::set_enabled(s, !enabled),
                    ))
                    .child(
                        text(label)
                            .font(k.ty.ui_medium)
                            .color(k.c.text_base)
                            .wrap()
                            .grow(1.0)
                            .w(0.0)
                            // Where that is not to be had, the button goes below.
                            .min_w(180.0),
                    )
                    .children((!none).then(|| add_button(k))),
                if none {
                    let title = "empty_state.app_launcher_title";
                    frame::nothing(k, &icons::ROCKET, title, "empty_state.app_launcher_description", add_button(k))
                } else {
                    frame::split(list(k, data), editor(k, data))
                },
            ]
        }
    };
    Frame {
        key: "app-launcher",
        title: words("dialog.app_launcher.header"),
        detail: None,
        width: 840.0,
        body,
        footer: Vec::new(),
    }
    .build(k, layer);
}
