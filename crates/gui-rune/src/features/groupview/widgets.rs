//! The form fields and small pieces the dialogs and tabs share.

use rune::{El, ScrollSpec, TextEdit, Tx, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit, Select, TextArea, TextInput};

use crate::i18n;
use crate::state::State;

pub type Edit = fn(&mut State) -> &mut TextEdit;

/// A tab's body. The whole page scrolls, so this only pads.
pub fn scroller(key: &str, pad: f32, content: El) -> El {
    col().key(key.to_owned()).w_full().child(content.w_full().px(pad).pb(16.0))
}

/// The body of a dialog, which scrolls when the window is short.
pub fn form(key: &str) -> El {
    col().key(key.to_owned()).w_full().shrink().min_h(0.0).gap(12.0)
}

pub fn scrolling(key: &str, body: El) -> El {
    col().key(format!("{key}-scroll")).w_full().shrink().min_h(0.0).max_h(crate::ui::DIALOG_BODY).scroll(ScrollSpec::default()).child(body.py(2.0))
}

pub fn caption(k: &Kit, label: &str) -> El {
    text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted).wrap()
}

pub fn note(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap()
}

pub fn problem(k: &Kit, content: &str) -> El {
    text(content.to_owned()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap()
}

/// A control, or a few, under what they are called.
pub fn group(k: &Kit, label: &str, body: El) -> El {
    col().w_full().gap(4.0).child(caption(k, label)).child(body)
}

/// A field with a line under it on what it takes, or what is wrong with it.
pub fn hinted(field: El, hint: El) -> El {
    col().w_full().gap(4.0).child(field).child(hint)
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

/// A box to tick with a line under its name on what it does.
pub fn explained(
    k: &Kit,
    key: &str,
    (label, help): (&str, &str),
    on: bool,
    enabled: bool,
    toggle: impl Fn(&mut State) + 'static,
) -> El {
    let tick = check(k, key, label, on, enabled, toggle);
    if help.is_empty() {
        return tick;
    }
    // It starts where the name does, beside the box.
    col().w_full().gap(2.0).child(tick).child(note(k, help).pl(28.0))
}

/// Boxes to tick, one under the other.
pub fn checks(boxes: impl IntoIterator<Item = El>) -> El {
    col().w_full().gap(6.0).pt(2.0).children(boxes)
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
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .appearance(rune_kit::SelectAppearance::Field)
        .fill()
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
        .child(button(k, "dialog-cancel", &i18n::display("common.actions.cancel"), ButtonVariant::Neutral, |s, _| {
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

/// Long text in full.
pub fn prose(k: &Kit, content: &str) -> El {
    text(crate::ui::tidy(content)).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere().w_full()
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

/// Hands the list that is being edited to a change.
type ListEdit = fn(&mut State, &dyn Fn(&mut Vec<String>));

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
    edit: ListEdit,
) -> El {
    let offered = crate::trust::fallback_language_options();
    let picker = crate::ui::language_picker(s, k, layer, key, (chosen, &offered, limit), edit);
    col().w_full().gap(4.0).child(caption(k, label)).child(picker)
}
