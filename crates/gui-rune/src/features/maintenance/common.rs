//! What every maintenance dialog is made from.

use rune::{El, ScrollSpec, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit, Progress};
use serde::Serialize;
use serde_json::Value;

use crate::i18n;
use crate::state::State;

pub(super) fn words(key: &str) -> String {
    i18n::display(key)
}

pub(super) fn with(key: &str, values: &[(&str, &str)]) -> String {
    i18n::display_with(key, values)
}

/// A host answer as JSON, which is what the views read.
pub(super) fn json<T: Serialize, E: std::fmt::Display>(
    result: Result<T, E>,
) -> Result<Value, String> {
    let value = result.map_err(|error| error.to_string())?;
    serde_json::to_value(value).map_err(|error| error.to_string())
}

pub(super) fn str_at<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// `1.4 GB`, in the largest unit that reads well.
pub(super) fn bytes(bytes: u64) -> String {
    crate::bytes::format_bytes(bytes as f64)
}

/// A stored timestamp in the user's own time, or as written when unreadable.
pub(super) fn date(stamp: &str) -> String {
    crate::i18n::moment::written(stamp, crate::i18n::moment::full)
}

pub(super) fn note(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
}

pub(super) fn warning(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap().w_full()
}

pub(super) fn heading(k: &Kit, words: impl Into<String>) -> El {
    crate::ui::heading(k, &words.into()).pt(8.0)
}

/// Shown until the content has been read.
pub(super) fn loading(k: &Kit) -> El {
    note(k, words("common.loading")).key("loading")
}

/// A field with its name above it. The kit's own label is only read aloud.
pub(super) fn field(k: &Kit, label: &str, control: El) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(control)
}

/// A path field with the button that picks the path beside it.
pub(super) fn path_field(
    k: &Kit,
    label: &str,
    input: El,
    key: &str,
    browse: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let browse =
        button(k, key, &words("dialog.screenshot_metadata.browse"), ButtonVariant::Neutral, browse);
    field(k, label, row().w_full().gap(8.0).items_center().child(input.grow(1.0).w(0.0)).child(browse))
}

/// A boxed block of related lines.
pub(super) fn boxed(k: &Kit, lines: impl IntoIterator<Item = El>) -> El {
    col()
        .w_full()
        .gap(4.0)
        .padding(12.0)
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .children(lines)
}

/// A setting: its name and explanation on the left, the control on the right.
pub(super) fn line(k: &Kit, label: &str, detail: Option<&str>, control: El) -> El {
    let mut left = col().grow(1.0).shrink().gap(2.0).child(
        text(label.to_owned()).font(k.ty.ui).color(k.c.text_base).wrap().w_full(),
    );
    if let Some(detail) = detail {
        left = left.child(note(k, detail));
    }
    if crate::ui::phone() {
        // Where the words would get too narrow a column, the control goes under them.
        return row().w_full().gap(10.0).items_center().flex_wrap().child(left.min_w(190.0)).child(control);
    }
    row().w_full().gap(16.0).items_center().child(left).child(control)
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

/// Right-aligned buttons that wrap on a narrow window.
pub(super) fn actions(items: impl IntoIterator<Item = El>) -> El {
    row().w_full().gap(8.0).flex_wrap().items_center().justify_end().children(items)
}

/// A button that opens a web page.
pub(super) fn link(k: &Kit, key: &str, label: &str, url: impl Into<String>) -> El {
    let url = url.into();
    crate::ui::text_link(k, key, label, move |s, tx| open_url(s, tx, &url))
}

pub(super) fn open_url(s: &mut State, tx: &mut Tx, url: &str) {
    if let Err(error) = tx.open_url(url) {
        s.ui.toasts.error(error.to_string());
    }
}

/// A progress bar with what is happening above it; `None` is unmeasured.
pub(super) fn progress(k: &Kit, label: &str, percent: Option<u64>) -> El {
    let shown = percent.map_or_else(|| label.to_owned(), |p| format!("{label} · {p}%"));
    col()
        .key("progress")
        .w_full()
        .gap(6.0)
        .child(note(k, shown))
        .child(Progress::new(percent.map(|p| p.min(100) as f32 / 100.0)).build(k))
}

/// One dialog. The body scrolls; the footer stays in view.
pub(super) struct Frame<'a> {
    pub name: &'static str,
    pub title: String,
    pub detail: Option<String>,
    pub width: f32,
    pub body: Vec<El>,
    pub footer: Vec<El>,
    /// `None` while the dialog must stay, such as during a copy.
    pub close: Option<&'a dyn Fn(Dialog) -> Dialog>,
}

impl Frame<'_> {
    pub(super) fn build(self, k: &Kit, layer: &mut Vec<El>) {
        let name = self.name;
        let content = col()
            .key(format!("maintenance-body:{name}"))
            .w_full()
            .shrink()
            .min_h(0.0)
            .max_h(crate::ui::DIALOG_BODY)
            .gap(10.0)
            .px(16.0)
            .pt(2.0)
            .pb(16.0)
            .scroll(ScrollSpec::default())
            .children(self.body)
            .on_visible(move |s: &mut State, on, tx| {
                if on {
                    super::load(s, name, tx);
                } else if s.features.maintenance.loaded.as_deref() == Some(name) {
                    s.features.maintenance.loaded = None;
                }
            });
        let mut dialog = Dialog::new(format!("maintenance-{name}"), self.title)
            .open(true)
            .width(self.width)
            .fit()
            .child(content);
        if !self.footer.is_empty() {
            dialog = dialog.child(actions(self.footer).px(16.0).pb(16.0));
        }
        if let Some(detail) = self.detail {
            dialog = dialog.description(detail);
        }
        dialog = match self.close {
            Some(close) => close(dialog),
            None => dialog.close_disabled(true),
        };
        dialog.build(k, layer);
    }
}

/// The usual way out: clear `s.ui.open`.
pub(super) fn closes(dialog: Dialog) -> Dialog {
    dialog.on_close(super::close)
}

/// A select whose open state is this feature's own.
pub(super) fn select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    (key, label, width): (&str, &str, f32),
    (items, current): (Vec<(String, String)>, &str),
    choose: impl Fn(&mut State, String, &mut Tx) + Clone + 'static,
) -> El {
    let labels: Vec<String> = items.iter().map(|(_, shown)| shown.clone()).collect();
    let shown = items.iter().find(|(value, _)| value == current).map(|(_, shown)| shown.clone());
    let id = format!("maintenance-select:{key}");
    let toggle = id.clone();
    rune_kit::Select::new(id.clone(), &labels)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&labels))
        .label(label.to_owned())
        .appearance(rune_kit::SelectAppearance::Field)
        .width(width)
        .current(shown.as_deref())
        .open(s.features.maintenance.menu.as_deref() == Some(id.as_str()))
        .on_toggle(move |s: &mut State| {
            let menu = &mut s.features.maintenance.menu;
            *menu = if menu.as_deref() == Some(toggle.as_str()) { None } else { Some(toggle.clone()) };
        })
        .on_close(|s: &mut State| s.features.maintenance.menu = None)
        .on_choose(move |s: &mut State, picked: &str, tx| {
            s.features.maintenance.menu = None;
            if let Some((value, _)) = items.iter().find(|(_, shown)| shown == picked) {
                choose(s, value.clone(), tx);
            }
        })
        .build(k, layer)
}

/// A preference's row name, as `configRepository` writes it.
pub(super) fn config_key(name: &str) -> String {
    let stripped = name.strip_prefix("VRCX_").unwrap_or(name);
    format!("config:vrcx_{}", stripped.to_lowercase())
}

/// The stored values of `names`, empty for one never written. Blocks.
pub(super) fn read_config<const N: usize>(
    host: &crate::backend::Host,
    names: [&str; N],
) -> Result<[Option<String>; N], String> {
    let rows = host.local_data().config_list_values().map_err(|error| error.to_string())?;
    Ok(names.map(|name| {
        let key = config_key(name);
        rows.iter()
            .find(|row| row.key == key)
            .map(|row| row.value.clone())
            .filter(|value| value != "undefined")
    }))
}

/// Writes preferences. Blocks.
pub(super) fn write_config(
    host: &crate::backend::Host,
    values: Vec<(&str, String)>,
) -> Result<(), String> {
    let entries = values
        .into_iter()
        .map(|(name, value)| vrcx_0_contracts::ConfigWriteEntry { key: config_key(name), value })
        .collect();
    host.config_set_values(entries).map_err(|error| error.to_string())
}

/// A kit checkbox whose sentence wraps inside the dialog; the whole line toggles it.
pub(super) fn wrapping_check(k: &Kit, check: Checkbox, sentence: &str) -> El {
    check
        .build(k)
        .label(sentence.to_owned())
        .w_full()
        .child(
            text(sentence.to_owned())
                .font(k.ty.text_small.lh(24.0))
                .color(k.c.std_text)
                .shrink()
                .min_w(0.0)
                .wrap()
                .a11y_hidden(),
        )
}
