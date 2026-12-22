//! The status bar: whether things work, what is running and the quick switches,
//! in one quiet line.

mod activity;
mod controls;
mod menus;

pub(in crate::shell) use controls::ask_isolation;

use rune::{Color, El, PointerPress, col, el, row, spacer, text};
use rune_kit::{Kit, Popover};
use serde_json::Value;

use self::activity::{now_playing, tasks};
use super::{config, slice};
use crate::i18n;
use crate::state::State;
use crate::statusbar::{Segment, format_app_uptime, format_status_date};
use crate::ui::{icons, status_color};

const STATUS_PAGE: &str = "https://status.vrchat.com/";

fn text_at<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or_default()
}

/// One segment: an optional light, its words and what a press does.
pub(in crate::shell) fn segment(k: &Kit, key: &str, light: Option<Color>, words: String) -> El {
    row()
        .key(key.to_owned())
        .label(words.clone())
        .h_full()
        
        .px(6.0)
        .gap(6.0)
        .items_center()
        .radius(4.0)
        .children(light.map(|color| el().size(6.0, 6.0).radius(3.0).fill(color)))
        .child(text(words).font(k.ty.small).color(k.c.text_muted))
}

fn pressable(k: &Kit, segment: El) -> El {
    segment.role("button").focusable(true).hover_fill(k.c.hover)
}

fn since(stamp: &str) -> Option<String> {
    let at = chrono::DateTime::parse_from_rfc3339(stamp).ok()?.timestamp_millis();
    Some(super::dock::text::duration(super::sync::now_ms() - at))
}

fn servers(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let link = &s.store.connection;
    let issue = !matches!(link.indicator.as_str(), "" | "none");
    let color = match link.indicator.as_str() {
        "" | "none" => status_color("active"),
        "major" | "critical" => status_color("busy"),
        _ => status_color("ask me"),
    };
    let name = i18n::display("status_bar.servers");
    let words = if issue && !link.summary.is_empty() { link.summary.clone() } else { name.clone() };
    let trigger = pressable(k, segment(k, "status-servers", Some(color), words))
        .on_press(|s: &mut State| s.ui.toggle("shell-servers"));
    let open = s.ui.is_open("shell-servers");
    let mut popover = Popover::new("shell-servers")
        .label(name)
        .trigger(trigger)
        .open(open)
        .padding(12.0)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        let (status, fetched, error) = slice::read(s, |sh| {
            let status = &sh.live.vrc_status;
            (
                text_at(status, "/status").to_owned(),
                format_status_date(status["lastFetchedAt"].as_str()),
                text_at(status, "/error").to_owned(),
            )
        });
        let summary = [&link.summary, &status]
            .into_iter()
            .find(|it| !it.is_empty())
            .cloned()
            .unwrap_or_else(|| i18n::display("status_bar.servers_ok"));
        let line = |words: String, color| text(words).font(k.ty.small).color(color).wrap();
        let body = col()
            .w(240.0)
            .gap(6.0)
            .child(text(summary).font(k.ty.ui).color(k.c.text_base).wrap())
            .children((!error.is_empty()).then(|| line(error, k.c.danger.icon)))
            .children((!fetched.is_empty()).then(|| line(fetched, k.c.text_faint)))
            .child(
                rune_kit::Button::new(i18n::t("ui.shell.open_status_page", "Open status page"))
                    .variant(rune_kit::ButtonVariant::Ghost)
                    .icon(&icons::EXTERNAL_LINK)
                    .on_press_tx(|s: &mut State, tx| {
                        s.backend.call(
                            "app__vrc_status_refresh",
                            |host| async move { host.refresh_vrc_status().await.map(|_| ()) },
                            |s, result, _tx| {
                                if let Err(error) = result {
                                    s.ui.toasts.error(error);
                                }
                            },
                        );
                        if let Err(error) = tx.open_url(STATUS_PAGE) {
                            s.ui.toasts.error(error.to_string());
                        }
                        s.ui.open = None;
                    })
                    .build(k)
                    .key("status-page"),
            );
        popover = popover.child(body);
    }
    popover.build(k, layer)
}

fn realtime(s: &State, k: &Kit) -> El {
    let link = &s.store.connection;
    let color = match (link.interrupted, link.realtime) {
        (true, _) => k.c.danger.icon,
        (false, true) => status_color("active"),
        (false, false) => k.c.icon_faint,
    };
    let mut words = i18n::display("status_bar.realtime_connection");
    if link.interrupted {
        words = format!("{words} · {}", i18n::display("status_bar.realtime_reconnecting"));
    }
    let error = slice::read(s, |sh| text_at(&sh.live.combined, "/backendRuntime/lastError").to_owned());
    let mut out = segment(k, "status-ws", Some(color), words);
    if link.interrupted {
        out = pressable(k, out).on_press(|s: &mut State| {
            s.backend.send("app__realtime_retry_now", |host| async move {
                host.retry_realtime_now();
                Ok::<_, String>(())
            });
        });
        if !error.is_empty() {
            out = out.help(error);
        }
    }
    out
}

fn vrchat(s: &State, k: &Kit) -> El {
    let running = s.store.connection.game_running;
    let (started, state_changed, joined, world) = slice::read(s, |sh| {
        let game = &sh.live.ancillary["gameProcessSnapshot"];
        let place = &sh.live.game_location;
        (
            text_at(game, "/lastGameStartedAt").to_owned(),
            text_at(game, "/lastGameStateChangedAt").to_owned(),
            text_at(place, "/createdAt").to_owned(),
            text_at(place, "/worldName").to_owned(),
        )
    });
    let mut lines = Vec::new();
    if running {
        let mut add = |key: &str, value: Option<String>| {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                lines.push(format!("{}: {value}", i18n::display(key)));
            }
        };
        add("app_menu.label.started_at", Some(format_status_date(Some(&started))));
        add("app_menu.label.session_duration", since(&started));
        add("app_menu.label.instance_duration", since(&joined));
        lines.extend((!world.is_empty()).then_some(world));
    } else if !state_changed.is_empty() {
        lines.push(format!(
            "{}: {}",
            i18n::display("app_menu.label.last_game_event"),
            format_status_date(Some(&state_changed))
        ));
    }
    let color = if running { status_color("active") } else { k.c.icon_faint };
    let out = segment(k, "status-vrchat", Some(color), "VRChat".to_owned());
    if lines.is_empty() { out } else { out.help(lines.join("\n")) }
}

fn steamvr(s: &State, k: &Kit) -> El {
    let running = s.store.connection.steamvr_running;
    let color = if running { status_color("active") } else { k.c.icon_faint };
    segment(k, "status-steamvr", Some(color), "SteamVR".to_owned())
}

fn queue(s: &State, k: &Kit) -> Option<El> {
    let (position, size, world) = slice::read(s, |sh| {
        let queue = &sh.live.queue;
        Some((
            queue["position"].as_i64()?,
            queue["queueSize"].as_i64().unwrap_or(0),
            text_at(queue, "/worldName").to_owned(),
        ))
    })?;
    let value = if position > 0 && size > 0 {
        format!("{position}/{size}")
    } else if position > 0 {
        i18n::display_with(
            "status_bar.instance_queue_position",
            &[("position", &position.to_string())],
        )
    } else {
        i18n::display("status_bar.instance_queue_waiting")
    };
    let words = format!("{} {value}", i18n::display("status_bar.instance_queue"));
    let out = segment(k, "status-queue", Some(status_color("ask me")), words);
    Some(if world.is_empty() { out } else { out.help(world) })
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let shown = s.status_bar;
    let sidebar = s.window_sidebar_mode;
    let is = |segment| sidebar || shown.is_visible(segment);
    let width = slice::read(s, |sh| sh.width);
    let narrow = width > 0.0 && width < super::NARROW_WINDOW;
    let mut left = row().key("status-left").h_full().min_w(0.0).gap(4.0).items_center();
    if is(Segment::Servers) {
        left = left.child(servers(s, k, layer));
    }
    if is(Segment::Ws) {
        left = left.child(realtime(s, k));
    }
    if !sidebar {
        if shown.is_visible(Segment::Vrchat) {
            left = left.child(vrchat(s, k));
        }
        if shown.is_visible(Segment::Steamvr) && !narrow {
            left = left.child(steamvr(s, k));
        }
        if shown.is_visible(Segment::InstanceQueue) {
            left = left.children(queue(s, k));
        }
        if shown.is_visible(Segment::NowPlaying) {
            left = left.children(now_playing(s, k));
        }
    }
    let mut right = row().key("status-right").h_full().gap(4.0).items_center();
    if !sidebar {
        right = right.children(tasks(s, k));
        if shown.is_visible(Segment::Clocks) {
            right = right.children(controls::clocks(s, k, layer, narrow));
        }
        if shown.is_visible(Segment::Zoom) {
            right = right.child(controls::zoom(s, k, layer));
        }
        if shown.is_visible(Segment::Uptime) {
            let words = format!(
                "{} {}",
                i18n::display("status_bar.app_uptime_short"),
                format_app_uptime(s.uptime_ms)
            );
            right = right.child(
                segment(k, "status-uptime", None, words)
                    .help(i18n::display("status_bar.app_uptime")),
            );
        }
        if shown.is_visible(Segment::Proxy) {
            right = right.child(controls::proxy(s, k));
        }
    }
    right = right.children(controls::toggles(s, k, layer));
    row()
        .key("status-bar")
        .w_full()
        .h(28.0)
        
        .px(8.0)
        .gap(8.0)
        .items_center()
        .fill(k.c.bg_deep)
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted)
        .on_secondary_press(|s: &mut State, at, _tx| open_menu(s, slice::Target::StatusBar, at))
        .child(left)
        .child(spacer())
        .child(right)
}

fn open_menu(s: &mut State, target: slice::Target, at: PointerPress) {
    slice::edit(s, |sh| sh.context = Some(slice::Context { target, at }));
}

/// The right-click menu of the bar and of its switches.
pub fn context_menu(s: &State, k: &Kit, layer: &mut Vec<El>, target: &slice::Target, at: PointerPress) {
    menus::context_menu(s, k, layer, target, at);
}

/// The stored clocks, or the three the web build starts with.
fn stored_clocks(s: &State) -> ([i64; 3], usize) {
    slice::read(s, |sh| {
        let local = i64::from(chrono::Local::now().offset().local_minus_utc()) / 3600;
        let mut offsets = [if local >= 0 { -5 } else { 9 }, local, 0];
        let stored: Vec<Value> = config::get(sh, config::STATUS_CLOCKS)
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default();
        for (slot, entry) in offsets.iter_mut().zip(&stored) {
            *slot = controls::parse_offset(entry);
        }
        let count = config::get(sh, config::STATUS_CLOCK_COUNT)
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(1);
        (offsets, count.min(3))
    })
}
