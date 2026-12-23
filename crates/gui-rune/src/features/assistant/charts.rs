//! The bar charts a reply's tools reported.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::model::Message;
use super::wire::Chart;
use crate::i18n;
use crate::state::State;

const VISIBLE: usize = 2;
const COLUMN_HEIGHT: f32 = 120.0;

/// The charts of each tool's latest call, oldest tool first.
pub fn of(message: &Message) -> Vec<&Chart> {
    let mut latest: Vec<(&str, &[Chart])> = Vec::new();
    for call in message.tools.iter().filter(|call| !call.charts.is_empty()) {
        latest.retain(|(name, _)| *name != call.name);
        latest.push((&call.name, &call.charts));
    }
    latest.into_iter().flat_map(|(_, charts)| charts).collect()
}

fn title(chart: &Chart) -> String {
    let key = match chart.kind.as_str() {
        "myPlaytime" => "my_playtime",
        "bestTimes" => "best_times",
        "friendPattern" => "friend_pattern",
        "topCompanions" => "top_companions",
        "topWorlds" => "top_worlds",
        _ => "shared_worlds",
    };
    i18n::display_with(
        &format!("assistant.chart.{key}"),
        &[("name", chart.subject.as_deref().unwrap_or_default())],
    )
}

fn label(axis: &str, key: &str) -> String {
    match axis {
        "hourOfDay" => format!("{key:0>2}:00"),
        "dayOfWeek" => {
            // Monday is day 0.
            let day = key.parse::<usize>().unwrap_or(0) % 7;
            i18n::display(&format!(
                "dialog.user.activity.days.{}",
                ["mon", "tue", "wed", "thu", "fri", "sat", "sun"][day],
            ))
        }
        _ => key.to_owned(),
    }
}

/// The value as drawn and as written: minutes become hours.
fn value(chart: &Chart, raw: i64) -> (f32, String) {
    if matches!(chart.kind.as_str(), "myPlaytime" | "topCompanions" | "topWorlds" | "sharedWorlds") {
        let hours = (raw as f64 / 6.0).round() / 10.0;
        let unit = i18n::display("view.activity.unit.hours");
        (hours as f32, format!("{hours}{unit}"))
    } else {
        (raw as f32, raw.to_string())
    }
}

fn card(k: &Kit, index: usize, chart: &Chart) -> El {
    let values: Vec<(f32, String)> = chart.points.iter().map(|p| value(chart, p.value)).collect();
    let max = values.iter().map(|(v, _)| *v).fold(0.0_f32, f32::max).max(f32::EPSILON);
    let ranking = matches!(
        chart.kind.as_str(),
        "bestTimes" | "topCompanions" | "topWorlds" | "sharedWorlds"
    );
    let body = if ranking {
        let mut rows = col().w_full().gap(4.0);
        for (point, (amount, written)) in chart.points.iter().zip(&values) {
            rows = rows.child(
                row()
                    .w_full()
                    .h(20.0)
                    .gap(8.0)
                    .items_center()
                    .child(
                        text(label(&chart.axis, &point.key))
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .truncate()
                            .w(140.0),
                    )
                    .child(
                        row().grow(1.0).w(0.0).child(
                            col()
                                .w_frac((amount / max).max(0.01))
                                .h(12.0)
                                .radius(3.0)
                                .fill(k.c.bg_accent),
                        ),
                    )
                    .child(text(written.clone()).font(k.ty.small).color(k.c.text_base).w(52.0)),
            );
        }
        rows
    } else {
        // Too many columns to name each one.
        let step = chart.points.len().div_ceil(8).max(1);
        let mut columns = row().w_full().gap(2.0).items_end();
        for (at, (point, (amount, written))) in chart.points.iter().zip(&values).enumerate() {
            let name = label(&chart.axis, &point.key);
            let tip = format!("{name}: {written}");
            let shown = if at % step == 0 { name } else { String::new() };
            columns = columns.child(
                col()
                    .key(format!("column-{at}"))
                    .grow(1.0)
                    .w(0.0)
                    .gap(4.0)
                    .items_center()
                    .role("img")
                    .label(tip.clone())
                    .help(tip)
                    .child(
                        col().w_full().h(COLUMN_HEIGHT).justify_end().child(
                            col()
                                .w_full()
                                .h((amount / max * COLUMN_HEIGHT).max(1.0))
                                .radius(3.0)
                                .fill(k.c.bg_accent),
                        ),
                    )
                    .child(text(shown).font(k.ty.small).color(k.c.text_faint)),
            );
        }
        columns
    };
    col()
        .key(format!("chart-{index}"))
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .child(text(title(chart)).font(k.ty.small_medium).color(k.c.text_muted))
        .child(body)
}

pub fn build(s: &State, k: &Kit, message: &Message) -> Vec<El> {
    let charts = of(message);
    let all = s.features.assistant.chat.all_charts.contains(&message.id);
    let hidden = if all { 0 } else { charts.len().saturating_sub(VISIBLE) };
    let mut out: Vec<El> = charts
        .iter()
        .take(charts.len() - hidden)
        .enumerate()
        .map(|(index, chart)| card(k, index, chart))
        .collect();
    if hidden > 0 {
        let id = message.id.clone();
        out.push(
            Button::new(i18n::display_with(
                "assistant.chart.show_more",
                &[("count", &hidden.to_string())],
            ))
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| {
                s.features.assistant.chat.all_charts.insert(id.clone());
            })
            .build(k)
            .key("charts-more")
            .self_start(),
        );
    }
    out
}
