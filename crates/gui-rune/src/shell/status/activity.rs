//! What is going on: the video playing and the long jobs.

use rune::{El, Icon, icon, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::{pressable, segment, text_at};
use crate::i18n;
use crate::shell::slice;
use crate::state::State;
use crate::ui::icons;

pub(super) fn clock(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (hours, minutes) = (seconds / 3600, seconds % 3600 / 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{:02}", seconds % 60)
    } else {
        format!("{minutes}:{:02}", seconds % 60)
    }
}

/// The video playing in the instance: title and how far in.
pub(super) fn now_playing(s: &State, k: &Kit) -> Option<El> {
    let playing = slice::read(s, |sh| sh.live.ancillary["nowPlaying"].clone());
    let url = text_at(&playing, "/url").to_owned();
    if url.is_empty() {
        return None;
    }
    let name = [text_at(&playing, "/name"), url.as_str()]
        .into_iter()
        .find(|it| !it.is_empty())
        .unwrap_or_default()
        .to_owned();
    let paused = playing["paused"].as_bool() == Some(true);
    let length = playing["length"].as_i64().unwrap_or(0);
    let mut at = playing["position"].as_i64().unwrap_or(0);
    if !paused {
        if let Ok(started) = chrono::DateTime::parse_from_rfc3339(text_at(&playing, "/startedAt")) {
            at += (crate::shell::sync::now_ms() - started.timestamp_millis()) / 1000;
        }
    }
    let progress = if length > 0 {
        format!("{} / {}", clock(at.min(length)), clock(length))
    } else {
        String::new()
    };
    let by = text_at(&playing, "/displayName");
    let mut help = vec![name.clone()];
    help.extend((!by.is_empty()).then(|| by.to_owned()));
    help.push(i18n::display("status_bar.now_playing_hint"));
    let copy = url.clone();
    Some(
        row()
            .key("status-playing")
            .role("button")
            .label(name.clone())
            .help(help.join("\n"))
            .h_full()
            .min_w(0.0)
            .px(6.0)
            .gap(6.0)
            .items_center()
            .radius(4.0)
            .hover_fill(k.c.hover)
            .on_press_tx(move |s: &mut State, tx| {
                if let Err(error) = tx.open_url(&url) {
                    s.ui.toasts.error(error.to_string());
                }
            })
            .on_secondary_press(move |s: &mut State, _at, tx| {
                tx.copy(&copy);
                s.ui.toasts.success(i18n::display("component.app_status_bar.toast.media_link_copied"));
            })
            .child(icon(if paused { &icons::PAUSE } else { &icons::MUSIC }, 12.0).color(k.c.icon_muted))
            .child(text(name).font(k.ty.small).color(k.c.text_base).max_w(220.0).truncate())
            .child(text(progress).font(k.ty.small).color(k.c.text_faint)),
    )
}

fn task(k: &Kit, key: &str, glyph: &'static Icon, words: String) -> El {
    segment(k, key, None, words).child(icon(glyph, 12.0).color(k.c.icon_muted))
}

/// Long jobs, shown only while they run or after they failed.
pub(super) fn tasks(s: &State, k: &Kit) -> Vec<El> {
    let (migration, backup, friends, graph, import) = slice::read(s, |sh| {
        (
            sh.live.ancillary["dataDirMigrationCurrentStatus"].clone(),
            sh.live.ancillary["profileBackupCurrentStatus"].clone(),
            sh.live.combined["backendRuntime"]["friendProfileLoad"].clone(),
            sh.live.ancillary["mutualGraphFetchStatus"].clone(),
            sh.live.collection_import.clone(),
        )
    });
    let mut out = Vec::new();
    let mut job = |status: &Value, key: &'static str, label: &str, dialog: &'static str| {
        let state = text_at(status, "/state");
        let failed = matches!(state, "error" | "retryable");
        if !failed && !matches!(state, "running" | "cancelling") {
            return;
        }
        let mut words = if failed {
            format!("{label}: {}", i18n::display("offline_record.webhook_result_failed"))
        } else {
            label.to_owned()
        };
        if let Some(percent) = status["percent"].as_u64().filter(|_| !failed) {
            words = format!("{words} {percent}%");
        }
        out.push(
            pressable(k, task(k, key, if failed { &icons::CIRCLE_ALERT } else { &icons::DATABASE }, words))
                .on_press(move |s: &mut State| s.ui.open = Some(format!("maintenance:{dialog}"))),
        );
    };
    job(&migration, "status-migration", &i18n::t("ui.shell.moving_data", "Moving data"), "data-dir");
    job(&backup, "status-backup", &i18n::display("profile_backup.header"), "profile-backup");
    let number = |value: &Value, key: &str| value[key].as_u64().unwrap_or(0);
    if matches!(text_at(&friends, "/status"), "running" | "cancelling") {
        let words = format!(
            "{} {}/{}",
            i18n::display("view.friend_list.loading.loading_friend_details"),
            number(&friends, "processed"),
            number(&friends, "total"),
        );
        out.push(task(k, "status-friend-load", &icons::USERS, words));
    }
    if matches!(text_at(&graph, "/status"), "running" | "cancelling") {
        let words = format!(
            "{} {}/{}",
            i18n::display("status_bar.mutual_graph"),
            number(&graph, "processedFriends"),
            number(&graph, "totalFriends"),
        );
        out.push(
            pressable(k, task(k, "status-mutual", &icons::WAYPOINTS, words)).on_press_tx(
                |s: &mut State, tx| crate::shell::go(s, crate::state::Route::ChartsMutual, tx),
            ),
        );
    }
    if text_at(&import, "/status") == "running" {
        let words = i18n::display_with(
            "status_bar.world_collection_importing",
            &[
                ("progress", &number(&import, "processed").to_string()),
                ("total", &number(&import, "total").to_string()),
            ],
        );
        out.push(task(k, "status-collection-import", &icons::DOWNLOAD, words));
    }
    out
}
