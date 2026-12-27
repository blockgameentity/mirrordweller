//! The activity tab: when they are about, by weekday and hour, and when that
//! overlaps with you.

use rune::{El, col, el, row, text};
use rune_kit::{IconButton, Kit, Spinner, Switch};
use serde_json::Value;

use super::activity::{self, PERIODS};
use super::load::is_me;
use super::model::{array, flag, number};
use super::tabs::{note, select, waiting};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const HOURS: [&str; 24] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
    "17", "18", "19", "20", "21", "22", "23",
];

fn day_name(day: usize) -> String {
    i18n::display(&format!("dialog.user.activity.days.{}", DAYS[day % 7]))
}

fn hours(start: i64, end: i64) -> String {
    format!("{start:02}:00–{end:02}:00")
}

fn period_select(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let options = PERIODS
        .iter()
        .map(|p| (*p, i18n::display(&format!("dialog.user.activity.period_{p}"))))
        .collect();
    select(s, k, layer, "activity-period", &s.features.profile.prefs.period, options, |s, p, _| {
        activity::set_period(s, p);
    })
}

/// Seven rows of twenty-four hours, from the day the week starts on.
fn chart(s: &State, k: &Kit, key: &'static str, view: &Value) -> El {
    let shade = array(view, "normalizedBuckets");
    let raw = array(view, "rawBuckets");
    let first = s.features.profile.prefs.week_start;
    let grid = (0..7).map(|row_index| {
        let day = (first + row_index) % 7;
        let cells = (0..24).map(|hour| {
            let index = day * 24 + hour;
            let value = shade.get(index).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let minutes = raw.get(index).and_then(Value::as_f64).unwrap_or(0.0).round();
            let help = format!(
                "{} {} · {minutes} {}",
                day_name(day),
                hours(hour as i64, hour as i64 + 1),
                i18n::display("dialog.user.activity.minutes_online"),
            );
            let fill = if value > 0.0 {
                k.c.bg_accent.alpha(0.2 + 0.8 * value.clamp(0.0, 1.0))
            } else {
                k.c.surface_raised
            };
            el()
                .key(format!("{key}-{index}"))
                .label(help.clone())
                .role("button")
                .help(help)
                .grow(1.0)
                .w(0.0)
                .h(14.0)
                .radius(2.0)
                .fill(fill)
                .on_press(move |s: &mut State| s.features.profile.activity.picked = Some(index))
        });
        row()
            .w_full()
            .gap(2.0)
            .items_center()
            .child(text(day_name(day)).font(k.ty.small).color(k.c.text_faint).w(34.0).truncate())
            .children(cells)
    });
    let scale = row()
        .w_full()
        .pl(36.0)
        .children((0..4).map(|i| {
            text(format!("{:02}", i * 6)).font(k.ty.small).color(k.c.text_faint).grow(1.0).w(0.0)
        }));
    col()
        .key(format!("{key}-chart"))
        .w_full()
        .gap(2.0)
        .on_secondary_press(|s: &mut State, _press, _tx| {
            let activity = &mut s.features.profile.activity;
            activity.pokes += 1;
            let hint = match activity.pokes {
                1 => "dialog.user.activity.chart_hint",
                2 => "dialog.user.activity.chart_hint_reply",
                _ => return,
            };
            s.ui.toasts.info(i18n::display(hint));
        })
        .children(grid)
        .child(scale)
}

/// The day and hour pressed last, spelled out for when there is no pointer.
fn picked(s: &State, k: &Kit, view: &Value) -> Option<El> {
    let index = s.features.profile.activity.picked?;
    let minutes = array(view, "rawBuckets").get(index)?.as_f64()?.round();
    let hour = (index % 24) as i64;
    let unit = i18n::display("dialog.user.activity.minutes_online");
    let line = format!("{} {} · {minutes} {unit}", day_name(index / 24), hours(hour, hour + 1));
    Some(text(line).font(k.ty.small).color(k.c.text_muted))
}

fn summary(k: &Kit, label: &str, value: String) -> El {
    row()
        .w_full()
        .gap(8.0)
        .child(text(label.to_owned()).font(k.ty.small).color(k.c.text_faint))
        .child(text(value).font(k.ty.small).color(k.c.text_base))
}

fn own_hours(s: &State, k: &Kit) -> El {
    let state = &s.features.profile.activity;
    let view = &state.view;
    let have = !view.is_null();
    if let Some(waiting) = waiting(k, &state.load, have, |s, _| activity::fetch(s, false)) {
        if !have {
            return waiting;
        }
    }
    if !flag(view, "hasAnyData") {
        return note(k, &i18n::display("dialog.user.activity.no_data_in_period"));
    }
    let mut block = col().w_full().gap(6.0);
    if number(view, "filteredEventCount") == 0 {
        return block.child(note(k, &i18n::display("dialog.user.activity.no_data_in_period")));
    }
    let day = number(view, "peakDayIndex");
    if (0..7).contains(&day) {
        let label = i18n::display("dialog.user.activity.most_active_day");
        block = block.child(summary(k, &label, day_name(day as usize)));
    }
    let (start, end) = (number(view, "peakHourStart"), number(view, "peakHourEnd"));
    if start >= 0 {
        let label = i18n::display("dialog.user.activity.most_active_time");
        block = block.child(summary(k, &label, hours(start, end)));
    }
    let mut block = block.child(chart(s, k, "activity", view));
    if let Some(line) = picked(s, k, view) {
        block = block.child(line);
    }
    block
}

fn exclude_controls(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let prefs = &s.features.profile.prefs;
    let (on, start, end) = (prefs.exclude_on, prefs.exclude_start, prefs.exclude_end);
    let label = i18n::display("dialog.user.activity.overlap.exclude_hours");
    let toggle = Switch::new(on)
        .label(label)
        .on_toggle_tx(move |s: &mut State, _| activity::set_exclude(s, !on, start, end))
        .build(k)
        .key("overlap-exclude");
    let mut controls = row().w_full().flex_wrap().gap(8.0).items_center().child(toggle);
    if on {
        let options = || HOURS.iter().map(|h| (*h, format!("{h:0>2}:00"))).collect::<Vec<_>>();
        let from = start.clamp(0, 23) as usize;
        let to = end.clamp(0, 23) as usize;
        controls = controls
            .child(select(s, k, layer, "exclude-start", HOURS[from], options(), move |s, h, _| {
                activity::set_exclude(s, true, h.parse().unwrap_or(start), end);
            }))
            .child(select(s, k, layer, "exclude-end", HOURS[to], options(), move |s, h, _| {
                activity::set_exclude(s, true, start, h.parse().unwrap_or(end));
            }));
    }
    controls
}

fn overlap(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let state = &s.features.profile.activity;
    let view = &state.overlap;
    let mut block = col()
        .w_full()
        .gap(6.0)
        .child(
            text(i18n::display("dialog.user.activity.overlap.header"))
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        );
    // Without anything to compare there are no hours to leave out, unless that is the reason.
    if flag(view, "hasOverlapData") || s.features.profile.prefs.exclude_on {
        block = block.child(exclude_controls(s, k, layer));
    }
    match &state.overlap_load {
        Load::Loading if view.is_null() => return block.child(Spinner::new().build(k)),
        Load::Failed(error) => return block.child(note(k, error)),
        _ => {}
    }
    if !flag(view, "hasOverlapData") {
        return block.child(note(k, &i18n::display("dialog.user.activity.overlap.no_data")));
    }
    block = block.child(
        text(format!("{}%", number(view, "overlapPercent"))).font(k.ty.ui_medium).color(k.c.text_base),
    );
    let (day, start, end) = (
        number(view, "bestDayIndex"),
        number(view, "bestHourStart"),
        number(view, "bestHourEnd"),
    );
    if (0..7).contains(&day) && start >= 0 {
        let label = i18n::display("dialog.user.activity.overlap.peak_overlap");
        let value = format!("{} {}", day_name(day as usize), hours(start, end));
        block = block.child(summary(k, &label, value));
    }
    block.child(chart(s, k, "overlap", view))
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let refresh = IconButton::new(&icons::REFRESH_CW)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("dialog.user.activity.refresh_hint"))
        .on_press(|s: &mut State| activity::fetch(s, true))
        .build(k)
        .key("activity-refresh");
    let mut header = row().w_full().gap(8.0).items_center().child(period_select(s, k, layer));
    let count = number(&s.features.profile.activity.view, "filteredEventCount");
    if count > 0 {
        let label = i18n::display("dialog.user.activity.total_events");
        let line = if label.contains("{count}") {
            i18n::display_with("dialog.user.activity.total_events", &[("count", &count.to_string())])
        } else {
            i18n::labelled(&label, count)
        };
        header = header.child(text(line).font(k.ty.small).color(k.c.text_muted));
    }
    let header = header.child(rune::spacer()).child(refresh);
    let mut page = col().w_full().gap(16.0).child(header).child(own_hours(s, k));
    if !is_me(s) {
        page = page.child(overlap(s, k, layer));
    }
    page
}
