//! The entries, built only for the lines on screen.

use std::borrow::Cow;

use rune::{El, GrowthSpec, ScrollSpec, TextHighlight, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use super::{LIST_KEY, load, toggle_line};
use crate::i18n;
use crate::state::State;
use crate::vrchatlog::{self, Entry, Matcher, ROW_HEIGHT};
use crate::ui;

/// Below this width the line and category columns give the message room.
const NARROW: f32 = 640.0;

const TIME_WIDTH: f32 = 128.0;

/// The byte ranges of `text` the search matches.
pub(super) fn matches(matcher: &Matcher, text: &str) -> Vec<std::ops::Range<usize>> {
    let mut at = 0;
    matcher
        .split(text)
        .into_iter()
        .filter_map(|segment| {
            let range = at..at + segment.text.len();
            at = range.end;
            segment.matched.then_some(range)
        })
        .collect()
}

fn level_color(k: &Kit, level: &str) -> rune::Color {
    match level {
        "Error" => k.c.danger.fg,
        "Warning" => k.c.warning.fg,
        _ => k.c.text_muted,
    }
}

/// Just the clock time of `2026.12.21 19:05:00`.
fn clock(timestamp: &str) -> &str {
    timestamp.rsplit(' ').next().unwrap_or(timestamp)
}

/// The column names, where all the columns are shown.
fn heading(k: &Kit) -> El {
    let name = |key: &str| {
        let label = i18n::display(&format!("view.tools.vrchat_log.column_{key}"));
        text(label).font(k.ty.small).color(k.c.text_faint).truncate()
    };
    row()
        .key("log-heading")
        .w_full()
        .h(ROW_HEIGHT)
        .px(crate::ui::edge())
        .gap(10.0)
        .items_center()
        .child(el().size(3.0, 16.0))
        .child(name("line").w(48.0))
        .child(name("time").w(TIME_WIDTH))
        .child(name("level").w(52.0))
        .child(name("category").w(128.0))
        .child(name("message").grow(1.0).w(0.0))
}

fn line_row(s: &State, k: &Kit, entry: &Entry, narrow: bool, matcher: Option<&Matcher>) -> El {
    let line = entry.line_number;
    let selected = s.features.tools.log.selected.contains(&line);
    let small = |content: String| text(content).font(k.ty.small).truncate();
    let more = entry.continuation_lines.len();
    let mut message = text(vrchatlog::plain(&entry.message).into_owned())
        .font(k.ty.small)
        .color(k.c.text_base)
        .grow(1.0)
        .w(0.0)
        .truncate();
    if let Some(matcher) = matcher {
        let color = k.c.warning.bg;
        message = message.highlight_texts(|shown| {
            matches(matcher, shown)
                .into_iter()
                .map(|range| TextHighlight::new(range, color))
                .collect::<Vec<_>>()
        });
    }
    let mut row = row()
        .key(format!("log-line-{line}"))
        .role("checkbox")
        .checked(selected)
        .label(format!("{line} {} {}", entry.level, vrchatlog::plain(&entry.message)))
        .focusable(true)
        .w_full()
        .h(ROW_HEIGHT)
        .px(12.0)
        .gap(10.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| toggle_line(s, line))
        .on_secondary_press(move |s: &mut State, at, _tx| {
            s.features.tools.log.menu = Some((line, at));
        });
    if selected {
        row = row.fill(k.c.surface_raised);
    }
    row.child(el().size(3.0, 16.0).radius(1.5).fill(if selected {
        k.c.text_accent
    } else {
        rune::Color::TRANSPARENT
    }))
    .children((!narrow).then(|| small(line.to_string()).color(k.c.text_faint).w(48.0)))
    .child(
        small(if narrow { clock(&entry.timestamp) } else { &entry.timestamp }.to_owned())
            .color(k.c.text_muted)
            .w(if narrow { 56.0 } else { TIME_WIDTH })
            .help(entry.timestamp.clone()),
    )
    .child(small(entry.level.clone()).color(level_color(k, &entry.level)).w(52.0))
    .children((!narrow).then(|| {
        let category = entry
            .category
            .as_deref()
            .map_or_else(|| "—".to_owned(), |it| vrchatlog::plain(it).into_owned());
        small(category.clone()).color(k.c.text_muted).w(128.0).help(category)
    }))
    .child(message.help(vrchatlog::entry_message_text(entry)))
    .children((more > 0).then(|| {
        let words = i18n::display_with(
            "view.tools.vrchat_log.continuation_count",
            &[("count", &more.to_string())],
        );
        text(words).font(k.ty.small).color(k.c.text_faint)
    }))
}

pub(super) fn list(s: &State, k: &Kit) -> El {
    let log = &s.features.tools.log;
    let older = log.older.map(|_| {
        let label = i18n::display("view.tools.vrchat_log.load_older");
        row().w_full().py(4.0).center().child(
            Button::new(label)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .icon(&ui::icons::CHEVRON_UP)
                .disabled(log.loading_older)
                .on_press(load::read_older)
                .build(k)
                .key("log-older"),
        )
    });
    let rows = col()
        .key("vrchat-log-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            log.entries.len(),
            ROW_HEIGHT,
            |s: &State, at| -> Cow<'_, str> {
                let line = s.features.tools.log.entries.get(at).map_or(0, |e| e.line_number);
                Cow::Owned(line.to_string())
            },
            |s: &State, at| {
                let log = &s.features.tools.log;
                let Some(entry) = log.entries.get(at) else { return el() };
                let narrow = log.width > 0.0 && log.width < NARROW;
                line_row(s, &ui::kit(s), entry, narrow, log.matcher().as_ref())
            },
        );
    let narrow = log.width > 0.0 && log.width < NARROW;
    let body = col()
        .key(LIST_KEY)
        .w_full()
        .grow(1.0)
        .h(0.0)
        .px(8.0)
        .scroll(ScrollSpec { stick_bottom: log.prefs.follow_latest })
        .children(older)
        .child(rows);
    col().w_full().h_full().children((!narrow).then(|| heading(k))).child(body)
}
