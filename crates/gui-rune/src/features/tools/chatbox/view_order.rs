//! Arranging pages and lines by dragging, as the local favourite groups are.

use rune::{El, col, row, text};
use rune_kit::shell::{Reorder, SidebarRow};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use vrcx_0_application_game::chatbox::ChatboxPage;

use super::{Chatbox, edit};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Which lists are being dragged.
#[derive(Debug, Clone, Default)]
pub struct Order {
    pub on: bool,
    pages: Reorder,
    /// One drag for each page's lines, by page id.
    lines: std::collections::BTreeMap<String, Reorder>,
}

/// A drop of the row at `from` onto the place `to`, as a move of so many steps.
pub fn steps(from: usize, to: usize) -> isize {
    if to >= from { (to - from).cast_signed() } else { -(from - to).cast_signed() }
}

fn drop_page(s: &mut State, from: usize, to: usize) {
    let config = s.features.tools.chatbox.config.as_ref();
    if let Some(id) = config.and_then(|c| c.pages.get(from)).map(|page| page.id.clone()) {
        edit::move_page(s, &id, steps(from, to));
    }
}

fn drop_line(s: &mut State, page: &str, from: usize, to: usize) {
    let config = s.features.tools.chatbox.config.as_ref();
    let line = config
        .and_then(|c| c.pages.iter().find(|it| it.id == page))
        .and_then(|page| page.lines.get(from))
        .map(|line| line.id.clone());
    if let Some(line) = line {
        edit::move_line(s, page, &line, steps(from, to));
    }
}

pub(super) fn toggle(k: &Kit, on: bool) -> El {
    let label = if on {
        i18n::display("view.tools.quick_access.done")
    } else {
        i18n::t("ui.tools.chatbox.arrange", "Reorder")
    };
    Button::new(label)
        .variant(if on { ButtonVariant::Contrast } else { ButtonVariant::Neutral })
        .control_size(ControlSize::Small)
        .icon(&icons::GRIP_VERTICAL)
        .on_press(move |s: &mut State| s.features.tools.chatbox.order.on = !on)
        .build(k)
        .key("chatbox-arrange")
}

/// The up and down buttons at the end of a row, for the keyboard.
fn arrows(
    k: &Kit,
    at: usize,
    count: usize,
    what: (&str, &str),
    go: impl Fn(&mut State, usize, usize) + Clone + 'static,
) -> El {
    let button = |key: &str, picture, label: &str, to: Option<usize>| {
        let go = go.clone();
        IconButton::new(picture)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.to_owned())
            .help(label.to_owned())
            .disabled(to.is_none())
            .on_press(move |s: &mut State| {
                if let Some(to) = to {
                    go(s, at, to);
                }
            })
            .build(k)
            .key(key.to_owned())
    };
    row()
        .key("arrows")
        .child(button("up", &icons::ARROW_UP, what.0, at.checked_sub(1)))
        .child(button("down", &icons::ARROW_DOWN, what.1, (at + 1 < count).then_some(at + 1)))
}

fn caption(k: &Kit, words: String) -> El {
    text(words).font(k.ty.small).color(k.c.text_muted).px(8.0).pt(4.0)
}

fn page_name(index: usize) -> String {
    i18n::display_with("view.tools.chatbox.pages.page", &[("index", &(index + 1).to_string())])
}

pub(super) fn lists(chatbox: &Chatbox, k: &Kit, pages: &[ChatboxPage]) -> Vec<El> {
    let order = &chatbox.order;
    let up = i18n::t("ui.tools.chatbox.page_up", "Move page up");
    let down = i18n::t("ui.tools.chatbox.page_down", "Move page down");
    let mut list = col().key("chatbox-order-pages").w_full();
    for (index, page) in pages.iter().enumerate() {
        let name = page_name(index);
        list = list.child(
            SidebarRow::new(name)
                .icon(&icons::GRIP_VERTICAL)
                .height(36.0)
                .trailing(arrows(k, index, pages.len(), (&up, &down), drop_page))
                .reorder(
                    &order.pages,
                    index,
                    pages.len(),
                    |s: &mut State| &mut s.features.tools.chatbox.order.pages,
                    drop_page,
                )
                .build(k)
                .key(format!("chatbox-order-page-{}", page.id)),
        );
    }
    let mut out = vec![list];
    let up = i18n::t("ui.tools.chatbox.line_up", "Move line up");
    let down = i18n::t("ui.tools.chatbox.line_down", "Move line down");
    for (index, page) in pages.iter().enumerate().filter(|(_, page)| !page.lines.is_empty()) {
        let drag = order.lines.get(&page.id).copied().unwrap_or_default();
        let count = page.lines.len();
        let mut list = col()
            .key(format!("chatbox-order-lines-{}", page.id))
            .w_full()
            .child(caption(k, page_name(index)));
        for (at, line) in page.lines.iter().enumerate() {
            let title = line.template.lines().next().filter(|it| !it.trim().is_empty());
            let title = title.map_or_else(
                || i18n::t("ui.tools.chatbox.empty_line", "Empty line"),
                str::to_owned,
            );
            let (moved, dragged, dropped) = (page.id.clone(), page.id.clone(), page.id.clone());
            let go = move |s: &mut State, from, to| drop_line(s, &moved, from, to);
            let go = std::rc::Rc::new(go);
            list = list.child(
                SidebarRow::new(title)
                    .icon(&icons::GRIP_VERTICAL)
                    .height(36.0)
                    .trailing(arrows(k, at, count, (&up, &down), move |s, from, to| go(s, from, to)))
                    .reorder(
                        &drag,
                        at,
                        count,
                        move |s: &mut State| {
                            let lines = &mut s.features.tools.chatbox.order.lines;
                            lines.entry(dragged.clone()).or_default()
                        },
                        move |s: &mut State, from, to| drop_line(s, &dropped, from, to),
                    )
                    .build(k)
                    .key(format!("chatbox-order-line-{}", line.id)),
            );
        }
        out.push(list);
    }
    out
}
