//! The form fields and small pieces the dialogs and tabs share.

use rune::{El, ScrollSpec, TextEdit, Tx, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit, Select, TextArea, TextInput};

use crate::i18n;
use crate::state::State;
use crate::ui::{text_actions, text_button};

pub type Edit = fn(&mut State) -> &mut TextEdit;

/// A tab's body. The whole page scrolls, so this only pads.
pub fn scroller(key: &str, pad: f32, content: El) -> El {
    col().key(key.to_owned()).w_full().child(content.w_full().px(pad).pb(16.0))
}

/// The body of a dialog, which scrolls when the window is short.
pub fn form(key: &str) -> El {
    col().key(key.to_owned()).w_full().shrink().min_h(0.0).gap(8.0)
}

pub fn scrolling(key: &str, body: El) -> El {
    col().key(format!("{key}-scroll")).w_full().shrink().min_h(0.0).max_h(crate::ui::DIALOG_BODY).scroll(ScrollSpec::default()).child(body)
}

pub fn caption(k: &Kit, label: &str) -> El {
    text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted).wrap()
}

pub fn note(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.small).color(k.c.text_muted).wrap()
}

pub fn problem(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(k.ty.small).color(k.c.danger.fg).wrap()
}

pub fn input(k: &Kit, key: &str, label: &str, edit: &TextEdit, on: Edit) -> El {
    col().w_full().gap(4.0).child(caption(k, label)).child(
        TextInput::new(edit).label(label.to_owned()).on_edit(on).build(k).key(key.to_owned()).w_full(),
    )
}

/// A field shown but not for changing.
pub fn locked(k: &Kit, key: &str, label: &str, edit: &TextEdit) -> El {
    col().w_full().gap(4.0).child(caption(k, label)).child(
        TextInput::new(edit).label(label.to_owned()).disabled(true).build(k).key(key.to_owned()).w_full(),
    )
}

pub fn area(k: &Kit, key: &str, label: &str, edit: &TextEdit, rows: usize, on: Edit) -> El {
    col().w_full().gap(4.0).child(caption(k, label)).child(
        TextArea::new(edit)
            .label(label.to_owned())
            .rows(rows)
            .on_edit(on)
            .build(k)
            .key(key.to_owned())
            .w_full(),
    )
}

pub fn check(
    k: &Kit,
    key: &str,
    label: &str,
    on: bool,
    enabled: bool,
    toggle: impl Fn(&mut State) + 'static,
) -> El {
    Checkbox::new(on)
        .label(label.to_owned())
        .disabled(!enabled)
        .on_toggle(toggle)
        .build(k)
        .key(key.to_owned())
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
    pick: impl Fn(&mut State, &str, &mut Tx) + Clone + 'static,
) -> El {
    let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
    let chosen = options.iter().find(|(value, _)| value == current).map(|(_, label)| label.clone());
    let control = Select::new(key, &labels)
        .label(label.to_owned())
        .current(chosen.as_deref())
        .placeholder(i18n::t("ui.groupview.choose", "Choose…"))
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, tx| {
            s.ui.open = None;
            if let Some((value, _)) = options.iter().find(|(_, known)| known == picked) {
                pick(s, value, tx);
            }
        })
        .build(k, layer);
    col().w_full().gap(4.0).child(caption(k, label)).child(control)
}

pub fn button(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.to_owned()).variant(variant).on_press_tx(press).build(k).key(key.to_owned())
}

/// "Cancel" and the dialog's one action.
pub fn footer(
    k: &Kit,
    action: &str,
    enabled: bool,
    extra: Option<El>,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .w_full()
        .gap(8.0)
        .pt(8.0)
        .items_center()
        .children(extra)
        .child(spacer())
        .child(button(k, "dialog-cancel", &i18n::display("common.actions.cancel"), ButtonVariant::Ghost, |s, _| {
            super::editor::close(s);
        }))
        .child(
            Button::new(action.to_owned())
                .variant(ButtonVariant::Contrast)
                .disabled(!enabled)
                .on_press_tx(act)
                .build(k)
                .key("dialog-action"),
        )
}

/// Long text cut to `lines`, with a way to read the rest beside its other `actions`.
pub fn expandable(s: &State, k: &Kit, key: &str, content: &str, lines: usize, actions: Vec<El>) -> El {
    let open = s.features.groupview.expanded.contains(key);
    let content = crate::ui::tidy(content);
    let long = content.lines().count() > lines || content.chars().count() > lines * 40;
    let mut body = text(content).font(k.ty.ui).color(k.c.text_muted).wrap().w_full();
    if !open {
        body = body.max_lines(lines);
    }
    let more = long.then(|| {
        let label = if open {
            i18n::display("dialog.group.posts.collapse")
        } else {
            i18n::display("dialog.group.posts.expand")
        };
        let name = key.to_owned();
        text_button(k, &format!("expand-{key}"), &label, move |s, _| toggle(s, &name))
    });
    let block = col().w_full().gap(2.0).child(body);
    if more.is_none() && actions.is_empty() {
        return block;
    }
    block.child(text_actions(more.into_iter().chain(actions)))
}

pub fn toggle(s: &mut State, key: &str) {
    if !s.features.groupview.expanded.remove(key) {
        s.features.groupview.expanded.insert(key.to_owned());
    }
}

/// Adds `value`, or takes it out when it is there.
pub fn flip(list: &mut Vec<String>, value: &str) {
    match list.iter().position(|item| item == value) {
        Some(at) => {
            list.remove(at);
        }
        None => list.push(value.to_owned()),
    }
}

/// Up to `limit` spoken languages: the chosen ones, and a list to add from.
#[allow(clippy::too_many_arguments)]
pub fn languages(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    label: &str,
    chosen: &[String],
    limit: usize,
    list: fn(&mut State) -> &mut Vec<String>,
) -> El {
    let mut chips = row().w_full().gap(4.0).flex_wrap();
    for code in chosen {
        let value = code.clone();
        let name = format!("{} ✕", crate::trust::language_display_name(code));
        chips = chips.child(crate::ui::chip(k, &format!("{key}-{code}"), &name, true, move |s, _| {
            flip(list(s), &value);
        }));
    }
    // The label comes first: over the list of what can be added, or alone when full.
    let mut block = col().w_full().gap(4.0);
    if chosen.len() < limit {
        let options: Vec<(String, String)> = crate::trust::fallback_language_options()
            .into_iter()
            .filter(|(code, _)| !chosen.contains(code))
            .collect();
        block = block.child(select(s, k, layer, key, label, "", options, move |s, code, _| {
            flip(list(s), code);
        }));
    } else {
        block = block.child(caption(k, label));
    }
    block.child(chips)
}
