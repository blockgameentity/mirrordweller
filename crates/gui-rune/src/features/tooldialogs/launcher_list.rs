//! The apps down the left side of the launcher.

use rune::{El, Tx, col, row, text};
use rune_kit::Kit;
use vrcx_0_host_desktop::auto_launch::{AppLauncherEntry, AppLauncherEntryKind, AppLauncherScope};

use super::frame::{self, note, words};
use super::launcher::{self, Launcher};
use crate::state::State;

pub(super) const SCOPES: [(AppLauncherScope, &str); 3] = [
    (AppLauncherScope::All, "dialog.app_launcher.scope_all"),
    (AppLauncherScope::Desktop, "dialog.app_launcher.scope_desktop"),
    (AppLauncherScope::Vr, "dialog.app_launcher.scope_vr"),
];

fn scope_name(scope: AppLauncherScope) -> String {
    words(SCOPES.iter().find(|(value, _)| *value == scope).map_or("", |(_, key)| key))
}

fn target(entry: &AppLauncherEntry) -> String {
    match entry.kind {
        AppLauncherEntryKind::SteamApp if !entry.target.is_empty() => {
            format!("steam:{}", entry.target)
        }
        _ => entry.target.clone(),
    }
}

fn item(k: &Kit, data: &Launcher, entry: &AppLauncherEntry) -> El {
    let selected = data.draft.as_ref().is_some_and(|draft| draft.entry.id == entry.id);
    let run = data.snapshot.run(&entry.id);
    let color = if entry.enabled { k.c.text_base } else { k.c.text_muted };
    let mut detail = format!("{} \u{00b7} {}", scope_name(entry.scope), target(entry));
    if let Some(run) = run {
        let status = words(&format!("dialog.app_launcher.run_status_{}", run.status));
        detail = format!("{status} \u{00b7} {detail}");
    }
    let failed = run.is_some_and(|run| run.status == "failed");
    let (open, toggle) = (entry.id.clone(), entry.id.clone());
    let mut line = row()
        .w_full()
        .gap(8.0)
        .px(8.0)
        .py(6.0)
        .items_center()
        .radius(8.0)
        .child(frame::switch(
            k,
            &format!("launcher-on:{}", entry.id),
            &words("dialog.app_launcher.enabled"),
            entry.enabled,
            !data.saving,
            move |s, _tx| launcher::toggle_entry(s, &toggle),
        ))
        .child(
            col()
                .key(format!("launcher-entry:{}", entry.id))
                .role("button")
                .label(entry.name.clone())
                .grow(1.0)
                .shrink()
                .w(0.0)
                .gap(1.0)
                .on_press_tx(move |s: &mut State, _tx: &mut Tx| launcher::select(s, &open))
                .child(text(entry.name.clone()).font(k.ty.ui_medium).color(color).truncate())
                .child(
                    text(detail)
                        .font(k.ty.small)
                        .color(if failed { k.c.danger.fg } else { k.c.text_muted })
                        .truncate(),
                ),
        );
    line = if selected { line.fill(k.c.surface_raised) } else { line.hover_fill(k.c.hover) };
    line
}

pub(super) fn list(k: &Kit, data: &Launcher) -> El {
    let mut list = col().w_full().gap(2.0);
    if data.snapshot.entries.is_empty() {
        list = list
            .child(text(words("empty_state.app_launcher_title")).font(k.ty.ui_medium).color(k.c.text_base))
            .child(note(k, words("empty_state.app_launcher_description")));
    }
    list.children(data.snapshot.entries.iter().map(|entry| item(k, data, entry)))
}

