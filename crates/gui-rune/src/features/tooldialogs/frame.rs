//! The dialog frame and the controls every tool dialog shares.

use rune::{El, ScrollSpec, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Select, SelectAppearance, Switch};

use crate::i18n;
use crate::state::State;

pub(super) fn words(key: &str) -> String {
    i18n::display(key)
}

pub(super) fn with(key: &str, values: &[(&str, &str)]) -> String {
    i18n::display_with(key, values)
}

pub(super) fn note(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
}

pub(super) fn warning(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap().w_full()
}

pub(super) fn button(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.to_owned()).variant(variant).on_press_tx(press).build(k).key(key.to_owned())
}

pub(super) fn button_if(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    enabled: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(label.to_owned())
        .variant(variant)
        .disabled(!enabled)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

/// A row of buttons pushed to the right.
pub(super) fn actions(items: impl IntoIterator<Item = El>) -> El {
    row().w_full().gap(8.0).flex_wrap().items_center().justify_end().children(items)
}

/// Asks again after something could not be read.
pub(super) fn retry(k: &Kit, key: &str, again: fn(&mut State)) -> El {
    let label = words("common.action.retry");
    actions([button(k, key, &label, ButtonVariant::Neutral, move |s, _tx| again(s))])
}

/// A setting: what it is on the left, the control on the right.
/// A setting whose choice is wide: on a phone it stands under its words, which would
/// otherwise be left a column of one word a line.
pub(super) fn wide_line(k: &Kit, label: &str, detail: &str, control: El) -> El {
    if !crate::ui::phone() {
        return line(k, label, Some(detail), control);
    }
    col()
        .w_full()
        .gap(6.0)
        .child(text(label.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap().w_full())
        .child(note(k, detail))
        .child(control)
}

pub(super) fn line(k: &Kit, label: &str, detail: Option<&str>, control: El) -> El {
    let mut left = col()
        .grow(1.0)
        .shrink()
        .gap(2.0)
        .child(text(label.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap().w_full());
    if let Some(detail) = detail {
        left = left.child(note(k, detail));
    }
    row().w_full().gap(16.0).items_center().child(left).child(control)
}

pub(super) fn switch(
    k: &Kit,
    key: &str,
    label: &str,
    on: bool,
    enabled: bool,
    toggle: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Switch::new(on)
        .label(label.to_owned())
        .hide_label()
        .disabled(!enabled)
        .on_toggle_tx(toggle)
        .build(k)
        .key(key.to_owned())
}

/// A field with its name above it.
pub(super) fn field(k: &Kit, label: &str, control: El) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(control)
}

/// A select whose open state is this feature's own. `items` are (value, shown).
#[allow(clippy::too_many_arguments)]
pub(super) fn select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &str,
    label: &str,
    width: f32,
    items: Vec<(String, String)>,
    current: &str,
    choose: impl Fn(&mut State, String, &mut Tx) + Clone + 'static,
) -> El {
    let labels: Vec<String> = items.iter().map(|(_, shown)| shown.clone()).collect();
    let shown = items.iter().find(|(value, _)| value == current).map(|(_, shown)| shown.clone());
    let id = format!("tooldialogs-select:{key}");
    let toggle = id.clone();
    // Room for the longest choice and the chevron, in any language.
    let longest = labels.iter().map(|label| label.chars().count()).max().unwrap_or(0);
    let width = width.max(longest as f32 * 7.0 + 44.0);
    let width = if crate::ui::phone() { width.min(300.0) } else { width };
    Select::new(id.clone(), &labels)
        .label(label.to_owned())
        .appearance(SelectAppearance::Field)
        .width(width)
        .menu_width(width.max(220.0))
        .current(shown.as_deref())
        .open(s.features.tooldialogs.menu.as_deref() == Some(id.as_str()))
        .on_toggle(move |s: &mut State| {
            let menu = &mut s.features.tooldialogs.menu;
            *menu = if menu.as_deref() == Some(toggle.as_str()) {
                None
            } else {
                Some(toggle.clone())
            };
        })
        .on_close(|s: &mut State| s.features.tooldialogs.menu = None)
        .on_choose(move |s: &mut State, picked: &str, tx| {
            s.features.tooldialogs.menu = None;
            if let Some((value, _)) = items.iter().find(|(_, shown)| shown == picked) {
                choose(s, value.clone(), tx);
            }
        })
        .build(k, layer)
}

/// One dialog. The body scrolls; the footer stays in view.
pub(super) struct Frame {
    pub key: &'static str,
    pub title: String,
    pub detail: Option<String>,
    pub width: f32,
    pub body: Vec<El>,
    pub footer: Vec<El>,
}

impl Frame {
    pub(super) fn build(self, k: &Kit, layer: &mut Vec<El>) {
        let key = self.key;
        let content = col()
            .key(format!("tool-body:{key}"))
            .w_full()
            .shrink()
            .min_h(0.0)
            .max_h(crate::ui::DIALOG_BODY)
            .gap(10.0)
            .px(16.0)
            // Room for the outline of a field that comes first.
            .pt(2.0)
            .pb(16.0)
            .scroll(ScrollSpec::default())
            .children(self.body)
            // Loads a dialog something else opened by writing the string.
            .on_visible(move |s: &mut State, on, _tx| {
                if on {
                    super::load(s, key);
                } else if s.features.tooldialogs.loaded == Some(key) {
                    super::unload(s, key);
                }
            });
        let mut dialog = Dialog::new(format!("tool-{key}"), self.title)
            .open(true)
            .width(self.width)
            .fit()
            .on_close(super::close)
            .child(content);
        if !self.footer.is_empty() {
            dialog = dialog.child(actions(self.footer).px(16.0).pb(16.0));
        }
        if let Some(detail) = self.detail {
            dialog = dialog.description(detail);
        }
        dialog.build(k, layer);
    }
}

/// Said once, in the middle, with the way to begin.
pub(super) fn nothing(k: &Kit, picture: &'static rune::Icon, title: &str, detail: &str, begin: El) -> El {
    let empty = crate::ui::empty(k, picture, &words(title), &words(detail), Some(begin));
    rune::el().w_full().h(240.0).shrink().child(empty)
}

/// A list and its editor: side by side, or one over the other on a phone.
pub(super) fn split(left: El, right: El) -> El {
    if crate::ui::measure::phone() {
        return col().w_full().gap(16.0).child(left.w_full()).child(right.w_full());
    }
    row()
        .w_full()
        .gap(12.0)
        .items_start()
        .child(left.w(300.0))
        .child(right.grow(1.0).w(0.0))
}

/// A spinner standing where content is on its way.
pub(super) fn waiting(k: &Kit, height: f32) -> El {
    rune::el().key("waiting").w_full().h(height).shrink().center().child(rune_kit::Spinner::new().build(k))
}
