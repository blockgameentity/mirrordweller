//! The update dialog.

use rune::{El, col, text};
use rune_kit::{ButtonVariant, Kit};

use super::changelog::display_version;
use super::common::{self, Frame, button, str_at, words, with};
use super::updater;
use crate::state::State;

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.updater;
    let title = words("dialog.system.label.vrcx_0_update");
    if updater::check_disabled() {
        let build = "view.settings.general.application.update_check_disabled_build_description";
        Frame {
            name: "updater",
            title,
            detail: Some(words(build)),
            width: 480.0,
            body: vec![common::note(
                k,
                words("view.settings.general.application.update_check_disabled"),
            )],
            footer: Vec::new(),
            close: Some(&common::closes),
        }
        .build(k, layer);
        return;
    }
    let current = display_version(crate::VERSION);
    let latest = data.release.as_ref().map_or_else(
        || "-".to_owned(),
        |release| {
            let shown = str_at(release, "displayVersion");
            if shown.is_empty() {
                display_version(str_at(release, "canonicalVersion"))
            } else {
                shown.to_owned()
            }
        },
    );
    let switching = updater::switching(data);
    let up_to_date = !switching && data.release.is_some() && !data.newer;
    let channel = updater::selected(data);
    let detail = if switching {
        let channel = words(&format!("dialog.vrcx_updater.channel.{channel}"));
        with("dialog.vrcx_updater.channel.switch_description", &[("channel", &channel)])
    } else if up_to_date {
        words("dialog.vrcx_updater.latest_version")
    } else {
        with(
            "dialog.system.dynamic.version_summary",
            &[("current", &current), ("latest", &latest)],
        )
    };
    let mut body = Vec::new();
    if !updater::preview_build() {
        let items = ["stable", "beta"]
            .map(|channel| {
                (channel.to_owned(), words(&format!("dialog.vrcx_updater.channel.{channel}")))
            })
            .to_vec();
        let label = words("dialog.vrcx_updater.channel.label");
        let select = common::select(
            s,
            k,
            layer,
            ("update-channel", &label, 180.0),
            (items, channel),
            |s, channel, _tx| updater::choose_channel(s, &channel),
        );
        body.push(common::line(
            k,
            &label,
            Some(&words("dialog.vrcx_updater.channel.description")),
            select,
        ));
        if updater::current_channel() == "beta" && channel == "stable" {
            body.push(common::note(k, words("dialog.vrcx_updater.channel.stable_backup_hint")));
            body.push(common::actions([button(
                k,
                "update-backup",
                &words("dialog.vrcx_updater.channel.open_backup_tool"),
                ButtonVariant::Neutral,
                |s, _tx| s.ui.open = Some("maintenance:profile-backup".into()),
            )]));
        }
    }
    let (label, path) = if up_to_date {
        (words("message.vrcx_updater.current_version"), current)
    } else {
        (words("dialog.system.action.update_path"), format!("{current} → {latest}"))
    };
    body.push(common::boxed(
        k,
        [col()
            .gap(2.0)
            .child(common::note(k, label))
            .child(text(path).font(k.ty.body_medium).color(k.c.text_base))],
    ));
    let phase = str_at(&data.download, "phase");
    if updater::installable(data) && updater::downloading(data) {
        let percent = data.download["percent"].as_u64().unwrap_or(0);
        let label = if matches!(phase, "downloaded" | "installing") {
            words("message.vrcx_updater.installing_update")
        } else {
            crate::i18n::t("ui.maintenance.downloading_update", "Downloading the update")
        };
        body.push(common::progress(k, &label, Some(percent)));
    }
    if !data.detail.is_empty() {
        body.push(common::note(k, data.detail.clone()));
    }
    let mut footer = Vec::new();
    if updater::installable(data) {
        if updater::can_install(data) {
            footer.push(button(
                k,
                "update-install",
                &words("dialog.system.action.install_and_restart"),
                ButtonVariant::Contrast,
                updater::install,
            ));
        }
    } else if data.release.is_some() && !data.loading {
        let label = if switching {
            format!("dialog.vrcx_updater.channel.download_{channel}")
        } else {
            "nav_menu.update".to_owned()
        };
        footer.push(button(
            k,
            "update-open",
            &words(&label),
            ButtonVariant::Contrast,
            updater::open_release_page,
        ));
    }
    Frame {
        name: "updater",
        title,
        detail: Some(detail),
        width: 520.0,
        body,
        footer,
        close: Some(&common::closes),
    }
    .build(k, layer);
}
