//! The white frame under a printed screenshot, 2048×291 at full size. The
//! dialog previews the same elements scaled down.

use rune::{Color, El, TextStyle, col, el, row, spacer, text};
use vrcx_0_core::screenshots::ScreenshotShareFacts;

use super::print::{Content, Options, People, Style};
use super::share_messages::duration;
use crate::i18n::{display, display_with};
use crate::ui::{icons, kit::rgb};

pub const WIDTH: f32 = 2048.0;
pub const HEIGHT: f32 = 291.0;
const LEFT: f32 = 64.0;
const SPAN: f32 = 1920.0;
const MAX_NAMES: usize = 3;

fn date(ms: i64, format: &str) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .filter(|_| ms > 0)
        .map(|time| time.with_timezone(&chrono::Local).format(format).to_string())
        .unwrap_or_default()
}

fn dotted(parts: &[&str]) -> String {
    let shown: Vec<&str> = parts.iter().copied().filter(|part| !part.is_empty()).collect();
    shown.join(" \u{b7} ")
}

fn people(fact: &ScreenshotShareFacts, options: &Options, content: &Content) -> String {
    if fact.people.is_empty() {
        return String::new();
    }
    match options.people {
        People::Off => String::new(),
        People::Count => {
            super::pictures::counted("view.tools.screenshot_print.image.with_count", fact.people.len())
        }
        People::Names => {
            let names: Vec<&str> = fact
                .people
                .iter()
                .filter(|name| content.people.as_ref().is_none_or(|some| some.contains(name)))
                .map(String::as_str)
                .collect();
            if names.is_empty() {
                return String::new();
            }
            let shown = names[..names.len().min(MAX_NAMES)]
                .join(&display("view.tools.screenshot_print.image.name_separator"));
            if names.len() <= MAX_NAMES {
                display_with("view.tools.screenshot_print.image.with_names", &[("names", &shown)])
            } else {
                display_with(
                    "view.tools.screenshot_print.image.with_names_more",
                    &[
                        ("names", &shown),
                        ("count", &(names.len() - MAX_NAMES).to_string()),
                        ("total", &names.len().to_string()),
                    ],
                )
            }
        }
    }
}

struct Pen {
    scale: f32,
}

impl Pen {
    fn words(&self, value: String, size: f32, weight: f32, color: Color) -> El {
        let mut style = TextStyle::new(size * self.scale, weight);
        style.line_height = size * 1.25 * self.scale;
        text(value).font(style).color(color)
    }

    fn italic(&self, value: String, size: f32) -> El {
        let style = TextStyle::new(size * self.scale, 400.0).italic();
        text(value).font(style).color(rgb(0x00_0000)).truncate()
    }

    fn icon(&self, picture: &'static rune::Icon) -> El {
        rune::icon(picture, 34.0 * self.scale).color(rgb(0x56_5656))
    }

    fn gap(&self, width: f32) -> El {
        el().w(width * self.scale)
    }

    /// A line whose text sits on `baseline`, `size` points high.
    fn line(&self, baseline: f32, size: f32) -> El {
        row()
            .absolute(LEFT * self.scale, (baseline - size) * self.scale)
            .w(SPAN * self.scale)
            .items_center()
    }

    fn note(&self, note: &str, baseline: f32, size: f32) -> Option<El> {
        let note = note.trim();
        (!note.is_empty())
            .then(|| self.line(baseline, size).justify_center().child(self.italic(note.into(), size)))
    }
}

/// Extra lines: who was there, how many, and for how long.
fn extras(
    fact: &ScreenshotShareFacts,
    options: &Options,
    content: &Content,
) -> (String, String, String) {
    let room = fact
        .player_count
        .filter(|count| options.player_count && *count > 0)
        .map(|count| {
            display_with(
                "view.tools.screenshot_print.image.in_room",
                &[("count", &count.to_string())],
            )
        })
        .unwrap_or_default();
    let stay = fact
        .stay
        .filter(|_| options.stay)
        .map(|stay| {
            display_with(
                "view.tools.screenshot_print.image.stayed",
                &[("duration", &duration(stay.ms))],
            )
        })
        .unwrap_or_default();
    (people(fact, options, content), room, stay)
}

fn by_author(fact: &ScreenshotShareFacts) -> String {
    fact.world_author_name
        .as_ref()
        .filter(|name| !name.is_empty())
        .map(|name| {
            display_with("view.tools.screenshot_print.image.by_author", &[("author", name)])
        })
        .unwrap_or_default()
}

fn classic(pen: &Pen, fact: &ScreenshotShareFacts, options: &Options, content: &Content) -> Vec<El> {
    let black = rgb(0x00_0000);
    let muted = rgb(0x76_7676);
    let shrinking = |value: String| {
        pen.words(value, 35.0, 400.0, black).truncate().min_w(0.0)
    };
    let mut bottom = pen.line(270.0, 35.0);
    if let Some(author) = fact.author_name.as_ref().filter(|name| !name.is_empty()) {
        bottom = bottom
            .child(
                pen.words(
                    display("view.tools.screenshot_print.image.captured_by"),
                    35.0,
                    400.0,
                    black,
                )
                ,
            )
            .child(pen.gap(20.0))
            .child(pen.icon(&icons::USER))
            .child(pen.gap(13.0))
            .child(shrinking(author.clone()));
    }
    bottom = bottom.child(spacer()).child(pen.gap(64.0));
    if fact.captured_at_ms > 0 {
        bottom = bottom
            .child(pen.icon(&icons::CALENDAR))
            .child(pen.gap(6.0))
            .child(
                pen.words(date(fact.captured_at_ms, "%m/%d/%Y"), 35.0, 400.0, black)
                    ,
            );
    }
    if let Some(world) = fact.world_name.as_ref().filter(|name| !name.is_empty()) {
        bottom = bottom
            .child(pen.gap(11.0))
            .child(pen.icon(&icons::MAP_PIN))
            .child(pen.gap(11.0))
            .child(shrinking(world.clone()));
        let author = by_author(fact);
        if !author.is_empty() {
            bottom = bottom.child(pen.gap(10.0)).child(shrinking(author));
        }
    }
    let (who, room, stay) = extras(fact, options, content);
    let extra = pen
        .line(214.0, 30.0)
        .child(pen.words(who, 30.0, 400.0, muted).truncate().min_w(0.0))
        .child(spacer())
        .child(pen.gap(64.0))
        .child(pen.words(dotted(&[&room, &stay]), 30.0, 400.0, muted));
    pen.note(&content.note, 138.0, 72.0).into_iter().chain([extra, bottom]).collect()
}

fn modern(pen: &Pen, fact: &ScreenshotShareFacts, options: &Options, content: &Content) -> Vec<El> {
    let black = rgb(0x00_0000);
    let muted = rgb(0x76_7676);
    let (who, room, stay) = extras(fact, options, content);
    let when = date(fact.captured_at_ms, "%Y.%m.%d %H:%M");
    let world = fact.world_name.clone().unwrap_or_default();
    let (title, meta) = if world.is_empty() {
        (when.clone(), stay.clone())
    } else {
        (world, dotted(&[&by_author(fact), &when, &stay]))
    };
    let name = fact.author_name.clone().unwrap_or_default();
    let company = dotted(&[&who, &room]);
    let note = pen.note(&content.note, 84.0, 56.0);
    let title_y = if note.is_some() { 196.0 } else { 150.0 };
    let top = title_y - 44.0;

    let left = col()
        .grow(1.0)
        
        .min_w(0.0)
        .child(pen.words(title, 44.0, 500.0, black).truncate())
        .child(pen.words(meta, 28.0, 400.0, muted).truncate());
    let mut block = row()
        .absolute(LEFT * pen.scale, top * pen.scale)
        .w(SPAN * pen.scale)
        .items_stretch()
        .child(left);
    if !name.is_empty() || !company.is_empty() {
        let right = col()
            .max_w(SPAN / 2.0 * pen.scale)
            .items_end()
            .child(pen.words(name, 34.0, 500.0, black).truncate().pt(8.0 * pen.scale))
            .child(pen.words(company, 28.0, 400.0, muted).truncate());
        block = block
            .child(pen.gap(40.0))
            .child(el().w(2.0 * pen.scale).fill(rgb(0xd6_d6d6)))
            .child(pen.gap(40.0))
            .child(right);
    }
    note.into_iter().chain([block]).collect()
}

/// The frame as elements, `width` points wide.
pub fn view(
    fact: &ScreenshotShareFacts,
    options: &Options,
    content: &Content,
    width: f32,
) -> El {
    let pen = Pen { scale: width / WIDTH };
    let parts = match options.style {
        Style::Classic => classic(&pen, fact, options, content),
        Style::Modern => modern(&pen, fact, options, content),
    };
    el().w(width).h(HEIGHT * pen.scale).fill(rgb(0xff_ffff)).children(parts)
}
