//! Small pieces the head and the tabs share.

use rune::{El, TextEdit, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Progress, Select, TextInput, Tooltip};


use crate::state::State;

pub fn line(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap().w_full()
}

pub fn note(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()
}

pub fn caption(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.small_medium).color(k.c.text_faint).wrap().w_full()
}

pub fn small(
    k: &Kit,
    key: impl Into<String>,
    label: impl Into<String>,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.into())
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press_tx(press)
        .build(k)
        .key(key.into())
}

/// A quiet bordered label.
pub fn tag(k: &Kit, label: &str) -> El {
    row()
        .h(20.0)
        .px(8.0)
        .items_center()
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .child(text(label.to_owned()).font(k.ty.small).color(k.c.text_muted))
}

/// A score out of ten as a bar.
pub fn meter(k: &Kit, label: &str, score: i64) -> El {
    let score = score.clamp(0, 10);
    // One width for both meters, so their bars line up in every language.
    let longest = ["dialog.world.info.heat", "dialog.world.info.popularity"]
        .map(|key| crate::i18n::display(key).chars().count())
        .into_iter()
        .max()
        .unwrap_or_default();
    let width = (longest as f32 * 7.2).max(80.0);
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(label.to_owned()).font(k.ty.small).color(k.c.text_muted).w(width).truncate())
        .child(col().grow(1.0).w(0.0).max_w(160.0).child(Progress::new(Some(score as f32 / 10.0)).build(k)))
        .child(text(format!("{score}/10")).font(k.ty.small).color(k.c.text_muted))
}

/// `trigger` with `tip` shown while the pointer is on it.
pub fn tipped(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, trigger: El, tip: &str) -> El {
    let shown = s.features.worldview.tip.as_deref() == Some(key);
    let hovered = key.to_owned();
    let trigger = trigger.on_hover_change(move |s: &mut State, over, _| {
        let tip = &mut s.features.worldview.tip;
        if over {
            *tip = Some(hovered.clone());
        } else if tip.as_deref() == Some(hovered.as_str()) {
            *tip = None;
        }
    });
    Tooltip::new(key.to_owned()).trigger(trigger).text(k, tip).open(shown).build(k, layer)
}

/// A name and its value on one line, the value wrapping.
pub fn fact(k: &Kit, label: &str, value: &str) -> El {
    row()
        .w_full()
        .gap(8.0)
        // The label is the smaller of the two, so their first lines meet here.
        .child(text(label.to_owned()).pt(2.0).font(k.ty.small).color(k.c.text_muted).w(116.0).wrap())
        .child(text(value.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap().grow(1.0).min_w(0.0))
}

/// An ISO timestamp as local `2025-03-04 12:30`; anything else unchanged.
#[must_use]
pub fn date_time(iso: &str) -> String {
    stamp(iso, "%Y-%m-%d %H:%M")
}

#[must_use]
pub fn date(iso: &str) -> String {
    stamp(iso, "%Y-%m-%d")
}

fn stamp(iso: &str, format: &str) -> String {
    if iso.is_empty() {
        return "—".into();
    }
    chrono::DateTime::parse_from_rfc3339(iso.trim()).map_or_else(
        |_| iso.to_owned(),
        |time| time.with_timezone(&chrono::Local).format(format).to_string(),
    )
}

pub fn input(k: &Kit, key: &str, label: &str, edit: &TextEdit, on: fn(&mut State) -> &mut TextEdit) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(caption(k, label))
        .child(TextInput::new(edit).label(label.to_owned()).on_edit(on).build(k).key(key.to_owned()).w_full())
}

/// A drop-down of `(value, label)` pairs under a caption.
#[allow(clippy::too_many_arguments)]
pub fn select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    label: &str,
    current: &str,
    options: Vec<(String, String)>,
    pick: impl Fn(&mut State, &str) + Clone + 'static,
) -> El {
    let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
    let chosen = options.iter().find(|(value, _)| value == current).map(|(_, label)| label.clone());
    let control = Select::new(key, &labels)
        .label(label.to_owned())
        .current(chosen.as_deref())
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _| {
            s.ui.open = None;
            if let Some((value, _)) = options.iter().find(|(_, known)| known == picked) {
                pick(s, value);
            }
        })
        .build(k, layer);
    col().w_full().gap(4.0).child(caption(k, label)).child(control)
}
