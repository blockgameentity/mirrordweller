//! How the values in a line are written: only the settings for the values the
//! line actually uses.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Kit, Select, SelectAppearance, TextInput};
use vrcx_0_application_game::chatbox::{
    ChatboxFormats, ChatboxMemoryFormat, ChatboxMemoryUnit, ChatboxProgressStyle,
    ChatboxTemperatureUnit, CHATBOX_LIMITS,
};

use super::view_cards::say;
use super::{edit, Chatbox};
use crate::features::tools::common;
use crate::state::State;

/// The line whose formats are being drawn.
#[derive(Clone, Copy)]
pub(super) struct At<'a> {
    pub page: &'a str,
    pub line: &'a str,
}

fn word(key: &str) -> String {
    say(&format!("formats.{key}"))
}

fn labelled(k: &Kit, key: &str, label: String, control: El) -> El {
    row()
        .key(format!("format-{key}"))
        .gap(6.0)
        .items_center()
        .child(text(label).font(k.ty.small).color(k.c.text_muted))
        .child(control)
}

#[allow(clippy::too_many_arguments)]
fn select<V: Copy + PartialEq + 'static>(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    at: At,
    name: &str,
    label: String,
    options: Vec<(String, V)>,
    current: V,
    apply: fn(&mut ChatboxFormats, V),
) -> El {
    let id = format!("chatbox-format-{name}-{}-{}", at.page, at.line);
    let labels: Vec<&str> = options.iter().map(|(label, _)| label.as_str()).collect();
    let chosen = options.iter().find(|(_, value)| *value == current).map(|(label, _)| label.as_str());
    let (page, line) = (at.page.to_owned(), at.line.to_owned());
    let toggled = id.clone();
    let values = options.clone();
    let control = Select::new(id.clone(), &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .label(label.clone())
        .appearance(SelectAppearance::Field)
        .width(if values.iter().any(|(label, _)| label.chars().count() > 4) { 170.0 } else { 76.0 })
        .current(chosen)
        .open(s.ui.is_open(&id))
        .on_toggle(move |s: &mut State| s.ui.toggle(&toggled))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _tx| {
            s.ui.open = None;
            if let Some((_, value)) = values.iter().find(|(label, _)| label == picked) {
                let value = *value;
                edit::set_formats(s, &page, &line, |formats| apply(formats, value));
            }
        })
        .build(k, layer);
    labelled(k, name, label, control)
}

fn toggle(k: &Kit, at: At, name: &str, label: String, on: bool, apply: fn(&mut ChatboxFormats, bool)) -> El {
    let (page, line) = (at.page.to_owned(), at.line.to_owned());
    let control = common::switch(
        k,
        &format!("chatbox-format-{name}-{}-{}", at.page, at.line),
        &label,
        on,
        move |s, _tx| edit::set_formats(s, &page, &line, |formats| apply(formats, !on)),
    );
    labelled(k, name, label, control)
}

fn limit(chatbox: &Chatbox, k: &Kit, at: At) -> Option<El> {
    let key = edit::limit_key(at.page, at.line);
    let draft = chatbox.drafts.get(&key)?;
    let label = word("media_max_chars");
    let (page, line) = (at.page.to_owned(), at.line.to_owned());
    let (page_too, line_too) = (page.clone(), line.clone());
    let edited = key.clone();
    let input = TextInput::new(draft)
        .label(label.clone())
        .placeholder(word("media_max_chars_unlimited"))
        .width(Some(90.0))
        .on_edit(move |s: &mut State| -> &mut TextEdit {
            s.features.tools.chatbox.drafts.edit(&edited)
        })
        .on_blur(move |s: &mut State, _| edit::commit_limit(s, &page, &line))
        .on_submit(move |s: &mut State, _| edit::commit_limit(s, &page_too, &line_too))
        .build(k)
        .key(key);
    Some(labelled(k, "media-max-chars", label, input))
}

fn decimals() -> Vec<(String, u8)> {
    (0..=CHATBOX_LIMITS.max_decimals as u8).map(|n| (n.to_string(), n)).collect()
}

fn memory_formats() -> Vec<(String, ChatboxMemoryFormat)> {
    [
        ("percent", ChatboxMemoryFormat::Percent),
        ("used", ChatboxMemoryFormat::Used),
        ("usedOfTotal", ChatboxMemoryFormat::UsedOfTotal),
        ("total", ChatboxMemoryFormat::Total),
    ]
    .into_iter()
    .map(|(name, value)| (word(&format!("memory_{name}")), value))
    .collect()
}

fn units() -> Vec<(String, ChatboxMemoryUnit)> {
    vec![("GB".to_owned(), ChatboxMemoryUnit::Gb), ("MB".to_owned(), ChatboxMemoryUnit::Mb)]
}

/// The groups of controls for a line using `used`, one row each.
pub(super) fn controls(
    s: &State,
    chatbox: &Chatbox,
    k: &Kit,
    layer: &mut Vec<El>,
    at: At,
    formats: ChatboxFormats,
    used: &[&str],
) -> Option<El> {
    let has = |name: &str| used.contains(&name);
    let mut groups: Vec<Vec<El>> = Vec::new();

    let mut time = Vec::new();
    if has("time") {
        time.push(toggle(k, at, "hour12", word("hour12"), formats.hour12, |f, on| f.hour12 = on));
    }
    if has("time") || has("session") {
        time.push(toggle(k, at, "seconds", word("show_seconds"), formats.show_seconds, |f, on| {
            f.show_seconds = on;
        }));
    }
    groups.push(time);

    let mut media = Vec::new();
    if ["track", "title", "artist", "album"].iter().any(|name| has(name)) {
        media.extend(limit(chatbox, k, at));
    }
    if has("progress") {
        let styles = vec![
            ("━━━●─────".to_owned(), ChatboxProgressStyle::Line),
            ("▰▰▰▰▱▱▱▱".to_owned(), ChatboxProgressStyle::Blocks),
            ("●●●●○○○○".to_owned(), ChatboxProgressStyle::Dots),
        ];
        media.push(select(s, k, layer, at, "progress", word("progress"), styles, formats.progress, |f, v| {
            f.progress = v;
        }));
    }
    groups.push(media);

    if has("cpu") {
        groups.push(vec![select(s, k, layer, at, "cpu", word("cpu_decimals"), decimals(), formats.cpu_decimals, |f, v| {
            f.cpu_decimals = v;
        })]);
    }
    if has("memory") {
        let mut memory = vec![
            select(s, k, layer, at, "memory", word("memory"), memory_formats(), formats.memory, |f, v| {
                f.memory = v;
            }),
            select(s, k, layer, at, "memory-decimals", word("memory_decimals"), decimals(), formats.memory_decimals, |f, v| {
                f.memory_decimals = v;
            }),
        ];
        if formats.memory != ChatboxMemoryFormat::Percent {
            memory.push(select(s, k, layer, at, "memory-unit", word("memory_unit"), units(), formats.memory_unit, |f, v| {
                f.memory_unit = v;
            }));
        }
        groups.push(memory);
    }
    if has("gpu") {
        groups.push(vec![select(s, k, layer, at, "gpu", word("gpu_decimals"), decimals(), formats.gpu_decimals, |f, v| {
            f.gpu_decimals = v;
        })]);
    }
    if has("vram") {
        let mut vram = vec![
            select(s, k, layer, at, "vram", word("vram"), memory_formats(), formats.vram, |f, v| {
                f.vram = v;
            }),
            select(s, k, layer, at, "vram-decimals", word("vram_decimals"), decimals(), formats.vram_decimals, |f, v| {
                f.vram_decimals = v;
            }),
        ];
        if formats.vram != ChatboxMemoryFormat::Percent {
            vram.push(select(s, k, layer, at, "vram-unit", word("memory_unit"), units(), formats.vram_unit, |f, v| {
                f.vram_unit = v;
            }));
        }
        groups.push(vram);
    }
    if has("gputemp") {
        let scales = vec![
            ("°C".to_owned(), ChatboxTemperatureUnit::Celsius),
            ("°F".to_owned(), ChatboxTemperatureUnit::Fahrenheit),
        ];
        groups.push(vec![select(s, k, layer, at, "temperature", word("temperature_unit"), scales, formats.temperature_unit, |f, v| {
            f.temperature_unit = v;
        })]);
    }

    groups.retain(|group| !group.is_empty());
    if groups.is_empty() {
        return None;
    }
    Some(col().key("formats").w_full().gap(6.0).px(4.0).children(
        groups.into_iter().enumerate().map(|(index, group)| {
            row()
                .key(format!("formats-{index}"))
                .w_full()
                .gap(14.0)
                .items_center()
                .flex_wrap()
                .children(group)
        }),
    ))
}
