//! The panel under the top bar: the field, the groups and the keys.

use rune::{El, Key, KeyEvent, PointerPress, ScrollSpec, Tx, col, el, icon, row, text};
use rune_kit::{Kit, Spinner, TextInput};

use super::row::result_row;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub const COVER: &str = "command-cover";
const LIST: &str = "command-list";
const PAGE: usize = 6;

#[must_use]
pub fn row_key(index: usize) -> String {
    format!("command-row-{index}")
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.quick_search_open || !s.signed_in {
        return;
    }
    let panel = col()
        .key("command-panel")
        .role("dialog")
        .label(i18n::display("side_panel.search_placeholder"))
        .w_full()
        .max_w(640.0)
        .max_h(600.0)
        .shrink()
        .min_h(0.0)
        .clip_rounded(12.0)
        .modal(true, super::close)
        .on_key_preview(keys)
        .child(field(s, k))
        .child(list(s, k))
        .children(footer(s, k));
    layer.push(
        col()
            .key(COVER)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .px(12.0)
            .pt(48.0)
            .pb(16.0)
            .items_center()
            .fill(k.c.scrim)
            // Opening by any road ends here, the first time it is laid out.
            .on_layout_tx(|s: &mut State, _rect, tx: &mut Tx| super::begin(s, tx))
            .child(crate::ui::floating(k, panel, 12.0)),
    );
}

fn field(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.features.command.query)
        .plain()
        .width(None)
        .height(46.0)
        .text_style(rune::TextStyle::new(15.0, 450.0).lh(20.0))
        .leading_icon(&icons::SEARCH)
        .placeholder(i18n::t(
            "ui.command.placeholder",
            "Search, jump to a page, or paste a VRChat link or ID",
        ))
        .label(i18n::display("side_panel.search_input_placeholder"))
        .on_change(|s: &mut State, tx| {
            super::typed(s);
            tx.scroll_to_instant(LIST, 0.0, 0.0);
        })
        .on_edit(|s: &mut State| &mut s.features.command.query)
        .build(k)
        .key("command-input")
        .grow(1.0)
        .w(0.0);
    let busy = s.features.command.remote.loading || s.features.command.opening;
    row()
        .key("command-field")
        .w_full()
        .px(8.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(input)
        .children(busy.then(|| Spinner::new().build(k).key("command-busy")))
}

fn list(s: &State, k: &Kit) -> El {
    let slice = &s.features.command;
    let mut at = 0;
    let mut body = col()
        .key(LIST)
        .role("listbox")
        .w_full()
        .shrink()
        .min_h(0.0)
        .px(6.0)
        .pb(6.0)
        .scroll(ScrollSpec::default());
    for group in &slice.groups {
        body = body.child(
            text(group.section.title())
                .key(format!("command-head-{:?}", group.section))
                .font(k.ty.small_medium)
                .color(k.c.text_faint)
                .px(8.0)
                .pt(10.0)
                .pb(4.0),
        );
        for item in &group.items {
            body = body.child(result_row(s, k, item, at, at == slice.selected));
            at += 1;
        }
    }
    if at == 0 {
        body = body.child(
            text(i18n::display("side_panel.search_no_results"))
                .key("command-none")
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .padding(20.0),
        );
    }
    body
}

/// What the keys do on the selected row, and why results may be missing.
fn footer(s: &State, k: &Kit) -> Option<El> {
    let slice = &s.features.command;
    let hint = |keys: &str, what: String| {
        row()
            .gap(6.0)
            .items_center()
            .child(text(keys.to_owned()).font(k.ty.small_medium).color(k.c.text_muted))
            .child(text(what).font(k.ty.small).color(k.c.text_faint))
    };
    let second = slice.selected_item().and_then(super::perform::second);
    let trouble = (!slice.remote.problem.is_empty()).then(|| {
        row()
            .key("command-problem")
            .gap(6.0)
            .items_center()
            .shrink()
            .min_w(0.0)
            .help(slice.remote.problem.clone())
            .child(icon(&icons::TRIANGLE_ALERT, 12.0).color(k.c.warning.icon))
            .child(
                text(i18n::t("ui.command.partial", "Some results are missing"))
                    .font(k.ty.small)
                    .color(k.c.warning.fg)
                    .truncate(),
            )
    });
    let foot = row()
        .key("command-footer")
        .w_full()
        .h(32.0)
        .px(14.0)
        .gap(14.0)
        .items_center()
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted);
    if crate::ui::phone() {
        // A finger has no keys to be told about.
        return trouble.map(|trouble| foot.child(trouble));
    }
    let foot = foot
        .child(hint("\u{21b5}", i18n::display("common.actions.open")))
        .children(second.map(|label| hint("Ctrl \u{21b5}", label)))
        .children(trouble)
        .child(el().grow(1.0))
        .child(hint("Esc", i18n::display("common.actions.close")));
    Some(foot)
}

fn keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if crate::shortcuts::find(ev).is_some_and(|it| it.id == "quick-search") {
        super::close(s);
        return true;
    }
    let count = s.features.command.count();
    if ev.mods.alt || ev.mods.shift || count == 0 {
        return false;
    }
    let at = s.features.command.selected.min(count - 1);
    let next = match ev.key {
        Key::Up => (at + count - 1) % count,
        Key::Down => (at + 1) % count,
        Key::PageUp => at.saturating_sub(PAGE),
        Key::PageDown => (at + PAGE).min(count - 1),
        Key::Enter => {
            if let Some(item) = s.features.command.selected_item().cloned() {
                super::perform::run(s, &item, ev.mods.cmd, tx);
            }
            return true;
        }
        _ => return false,
    };
    select(s, next);
    // The first row brings its heading back with it.
    if next == 0 {
        tx.scroll_to_y(LIST, 0.0);
    } else {
        tx.scroll_into_view_in(LIST, row_key(next));
    }
    true
}

pub fn select(s: &mut State, index: usize) {
    s.features.command.selected = index;
    s.features.command.moved = true;
}

/// The pointer takes the selection only when it moves.
pub fn hover(index: usize) -> impl Fn(&mut State, PointerPress) + 'static {
    move |s: &mut State, _| {
        if s.features.command.selected != index {
            select(s, index);
        }
    }
}
