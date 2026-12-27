//! One setting row and the controls that go on its right.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Select, SelectAppearance, Slider, Switch, TextInput};

use super::control::{Control, Number};
use super::options::Options;
use super::{change, prefs, text as drafts};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::ui::icons;

/// The row every setting uses: what it is on the left, the control on the right.
#[must_use]
pub fn line(k: &Kit, s: &State, id: &str, label: &str, detail: Option<&str>, control: El) -> El {
    let marked = s.features.settings.highlight.as_deref() == Some(id);
    let phone = crate::shell::is_phone(s);
    // A phone has the control beside a short name and under a long one.
    let words = detail.is_some_and(|detail| !detail.is_empty());
    let least = match (phone, words) {
        (false, _) => 0.0,
        (true, true) => 190.0,
        (true, false) => (crate::ui::kit::drawn_width(label) + 4.0).min(190.0),
    };
    let mut body = row()
        .key(id.to_owned())
        .w_full()
        .gap(if phone { 10.0 } else { 16.0 })
        .items_center()
        .px(if phone { 8.0 } else { 12.0 })
        .py(8.0)
        .radius(8.0)
        .child(
            col()
                .grow(1.0)
                .min_w(least)
                .gap(2.0)
                .child(text(label.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap())
                .children(
                    detail
                        .filter(|detail| !detail.is_empty())
                        .map(|detail| note(k, detail)),
                ),
        )
        .child(control);
    if phone {
        body = body.flex_wrap();
    }
    if marked { body.fill(k.c.hover) } else { body }
}

/// Settings that belong together: a heading, and a frame with a line between the rows.
#[must_use]
pub fn card(k: &Kit, title: &str, rows: Vec<El>) -> El {
    let mut frame = col().w_full().radius(10.0).border(1.0, k.c.border_muted);
    for (at, row) in rows.into_iter().enumerate() {
        if at > 0 {
            frame = frame.child(crate::ui::divider(k).key(format!("line-{at}")));
        }
        frame = frame.child(row);
    }
    col()
        .key(format!("card-{title}"))
        .w_full()
        .gap(8.0)
        .pb(20.0)
        .child(text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).px(if crate::ui::phone() { 8.0 } else { 12.0 }))
        .child(frame)
}

/// A setting with more choices than fit beside its name: they stand under it.
#[must_use]
pub fn stacked(k: &Kit, s: &State, id: &str, label: &str, detail: Option<&str>, below: El) -> El {
    let head = line(k, s, id, label, detail, row());
    col().key(format!("{id}-stacked")).w_full().child(head).child(below.w_full().px(if crate::ui::phone() { 8.0 } else { 12.0 }).pb(10.0))
}

/// The small muted line under a label.
#[must_use]
pub fn note(k: &Kit, words: &str) -> El {
    text(words.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()
}

#[must_use]
pub fn controls(items: impl IntoIterator<Item = El>) -> El {
    row().gap(6.0).items_center().flex_wrap().shrink().min_w(0.0).children(items)
}

#[must_use]
pub fn button(
    k: &Kit,
    key: &str,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.to_owned())
        .variant(ButtonVariant::Neutral)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

/// The main answer of a dialog.
#[must_use]
pub fn primary(
    k: &Kit,
    key: &str,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.to_owned())
        .variant(ButtonVariant::Contrast)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

#[must_use]
pub fn switch(
    k: &Kit,
    key: &str,
    label: &str,
    on: bool,
    change: impl Fn(&mut State, bool, &mut Tx) + 'static,
) -> El {
    Switch::new(on)
        .label(label.to_owned())
        .hide_label()
        .on_toggle_tx(move |s: &mut State, tx| change(s, !on, tx))
        .build(k)
        .key(key.to_owned())
}

/// A select over `(value, shown label)` pairs.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn select(
    k: &Kit,
    s: &State,
    layer: &mut Vec<El>,
    key: &str,
    label: &str,
    items: Vec<(String, String)>,
    current: &str,
    choose: impl Fn(&mut State, String, &mut Tx) + Clone + 'static,
) -> El {
    let labels: Vec<String> = items.iter().map(|(_, shown)| shown.clone()).collect();
    let shown = items
        .iter()
        .find(|(value, _)| value == current)
        .map(|(_, shown)| shown.clone());
    let id = format!("select:{key}");
    let toggle = id.clone();
    Select::new(id.clone(), &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .label(label.to_owned())
        .appearance(SelectAppearance::Field)
        .width(crate::ui::kit::select_between(&labels, select_width(s), 300.0))
        .current(shown.as_deref())
        .open(s.ui.is_open(&id))
        .on_toggle(move |s: &mut State| s.ui.toggle(&toggle))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, tx| {
            s.ui.open = None;
            if let Some((value, _)) = items.iter().find(|(_, shown)| shown == picked) {
                choose(s, value.clone(), tx);
            }
        })
        .build(k, layer)
}

/// How wide the drop-downs of Settings are, unless a choice needs more.
#[must_use]
pub fn select_width(s: &State) -> f32 {
    if crate::shell::is_phone(s) { 168.0 } else { 220.0 }
}

/// The label of a fixed option.
#[must_use]
pub fn option_label(key: &str) -> String {
    match key {
        "ui.settings.webhook_generic" => i18n::t(key, "Generic JSON"),
        "ui.settings.webhook_discord" => i18n::t(key, "Discord"),
        _ => i18n::display(key),
    }
}

#[must_use]
pub fn labelled(options: Options) -> Vec<(String, String)> {
    options.iter().map(|(value, key)| ((*value).to_owned(), option_label(key))).collect()
}

/// A field that saves when Enter is pressed or "Save" is.
#[must_use]
pub fn input(
    k: &Kit,
    s: &State,
    key: &'static str,
    label: &str,
    hint: &str,
    width: f32,
    submit: impl Fn(&mut State, &mut Tx) + Clone + 'static,
) -> El {
    TextInput::new(&drafts::peek(s, key))
        .label(label.to_owned())
        .placeholder(hint.to_owned())
        .width(Some(width))
        .on_edit(move |s: &mut State| drafts::draft(s, key))
        .on_submit(submit)
        .build(k)
        .key(format!("input:{key}"))
}

fn number_field(k: &Kit, s: &State, label: &str, number: Number) -> El {
    let commit = move |s: &mut State, tx: &mut Tx| {
        let typed = drafts::peek(s, number.key).text.trim().parse::<i64>();
        match typed {
            Ok(value) => {
                let stored = value.clamp(number.min, number.max) * number.scale;
                change::set(s, number.key, stored.to_string(), tx);
            }
            Err(_) => s.ui.toasts.error(i18n::t("ui.settings.not_a_number", "Enter a whole number.")),
        }
        drafts::sync(s);
    };
    let changed =
        drafts::peek(s, number.key).text.trim() != drafts::shown_number(s, number);
    let unit = (!number.unit.is_empty())
        .then(|| text(i18n::display(number.unit)).font(k.ty.small).color(k.c.text_muted));
    let save = changed.then(|| {
        button(k, &format!("save:{}", number.key), &i18n::display("common.actions.save"), commit)
    });
    let field = input(k, s, number.key, label, "", 80.0, commit);
    controls([Some(field), unit, save].into_iter().flatten())
}

/// The row of a manifest entry whose control is a plain one.
#[must_use]
pub fn entry_row(
    k: &Kit,
    s: &State,
    layer: &mut Vec<El>,
    entry: &Entry,
    control: Control,
) -> Option<El> {
    let id = entry.id;
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let prefs = &s.features.settings.prefs;
    let (el, key) = match control {
        Control::Switch { key, inverted } => {
            let on = prefs.bool(key) != inverted;
            let el = switch(k, &format!("switch:{key}"), &label, on, move |s, value, tx| {
                change::set(s, key, (value != inverted).to_string(), tx);
            });
            (el, key)
        }
        Control::Choice { key, options } => {
            let el = select(k, s, layer, key, &label, labelled(options), &prefs.str(key), move |s, value, tx| {
                change::set(s, key, value, tx);
            });
            (el, key)
        }
        Control::Number(number) => (number_field(k, s, &label, number), number.key),
        Control::Percent { key } => (percent(k, s, key, &label), key),
        Control::Custom => return None,
    };
    let modified = prefs.raw(key).is_some_and(|value| value != prefs::default_of(key));
    let reset = modified.then(|| {
        IconButton::new(&icons::ROTATE_CCW)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .label(i18n::t("ui.settings.reset", "Reset to default"))
            .help(i18n::t("ui.settings.reset", "Reset to default"))
            .on_press_tx(move |s: &mut State, tx| change::reset(s, key, tx))
            .build(k)
            .key(format!("reset:{key}"))
    });
    let el = controls(reset.into_iter().chain([el]));
    Some(line(k, s, id, &label, detail.as_deref(), el))
}

/// A 0 to 100 slider that saves when the drag ends.
#[must_use]
pub fn percent(k: &Kit, s: &State, key: &'static str, label: &str) -> El {
    let stored = s.features.settings.prefs.int(key).clamp(0, 100) as f32;
    let value = match s.features.settings.sliding {
        Some((name, value)) if name == key => value,
        _ => stored,
    };
    let slider = Slider::new(format!("slider:{key}"), value)
        .range(0.0..=100.0)
        .step(1.0)
        .label(label.to_owned())
        .hide_label()
        .width(200.0)
        .on_change_tx(move |s: &mut State, value, done, tx| {
            if done {
                s.features.settings.sliding = None;
                change::set(s, key, (value.round() as i64).clamp(0, 100).to_string(), tx);
            } else {
                s.features.settings.sliding = Some((key, value));
            }
        })
        .build(&crate::ui::bright_knobs(k));
    let shown = text(format!("{}%", value.round()))
        .font(k.ty.small)
        .color(k.c.text_muted)
        .w(36.0);
    controls([slider, shown])
}
