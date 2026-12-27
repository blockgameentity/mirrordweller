//! The tabs of an open world, group, avatar or person: on one line that parts them
//! from what they show, with those that do not fit under "More".

use rune::{El, Tx, row};
use rune_kit::{Kit, Menu, MenuItem};

use super::blocks::{TAB_PAD, tab};
use crate::i18n;
use crate::state::State;

const GAP: f32 = 2.0;

/// One tab: what it is, its key, its name.
pub struct TabItem<T> {
    pub tab: T,
    pub key: String,
    pub name: String,
}

/// An estimate, a little generous, so that a tab never gets cut off.
fn width_of(name: &str) -> f32 {
    let letters: f32 = name
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | 't' | 'f' | 'r' | ' ' => 4.6,
            'm' | 'w' | 'M' | 'W' => 11.0,
            c if c.is_ascii_uppercase() => 8.6,
            c if c.is_ascii() => 7.2,
            _ => 13.0,
        })
        .sum();
    letters + TAB_PAD * 2.0
}

/// How many of `widths` go on a line of `room`, leaving space for "More" when some
/// do not. One always does.
fn fitting(widths: &[f32], more: f32, room: f32) -> usize {
    let all: f32 = widths.iter().map(|w| w + GAP).sum();
    if all <= room + GAP {
        return widths.len();
    }
    let mut used = more;
    let shown = widths
        .iter()
        .take_while(|width| {
            used += *width + GAP;
            used <= room
        })
        .count();
    shown.max(1)
}

/// `name` is the strip's own; its menu and its line are keyed by it. A tab that stands
/// under "More" gives that its name while it is open.
#[must_use]
pub fn tab_line<T: Copy + PartialEq + 'static>(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    name: &'static str,
    mut tabs: Vec<TabItem<T>>,
    open: T,
    choose: impl Fn(&mut State, T, &mut Tx) + Clone + 'static,
) -> El {
    let room = crate::shell::detail_room(s);
    let widths: Vec<f32> = tabs.iter().map(|item| width_of(&item.name)).collect();
    let more = i18n::display("accessibility.more");
    let mut shown = fitting(&widths, width_of(&more), room);
    if let Some(hidden) = tabs.iter().skip(shown).find(|item| item.tab == open) {
        shown = fitting(&widths, width_of(&hidden.name), room).min(shown);
    }
    let rest = tabs.split_off(shown);
    let mut line: Vec<El> = tabs
        .into_iter()
        .map(|item| {
            let choose = choose.clone();
            tab(k, &item.key, &item.name, item.tab == open, move |s, tx| choose(s, item.tab, tx))
        })
        .collect();
    if !rest.is_empty() {
        let hidden = rest.iter().find(|item| item.tab == open).map(|item| item.name.clone());
        let trigger = tab(k, &format!("{name}-more"), hidden.as_deref().unwrap_or(&more), hidden.is_some(), move |s, _| {
            s.ui.toggle(name);
        })
        .child(super::motion::chevron(true, 12.0, k.c.icon_muted).pin(None, Some(11.0), Some(-6.0), None));
        let mut menu = Menu::new(name)
            .trigger(trigger.mr(8.0))
            .open(s.ui.is_open(name))
            .on_close(|s: &mut State| s.ui.open = None);
        for item in rest {
            let choose = choose.clone();
            menu = menu.item(MenuItem::new(item.name).checked(item.tab == open).on_select_tx(
                move |s: &mut State, tx| {
                    s.ui.open = None;
                    choose(s, item.tab, tx);
                },
            ));
        }
        line.push(menu.build(k, layer));
    }
    row()
        .key(format!("{name}-line"))
        .role("tablist")
        .focus_group()
        .w_full()
        .gap(GAP)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .children(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_go_under_more_only_when_they_do_not_fit() {
        let widths = [60.0, 70.0, 80.0, 90.0];
        assert_eq!(fitting(&widths, 50.0, 400.0), 4);
        assert_eq!(fitting(&widths, 50.0, 200.0), 2);
        assert_eq!(fitting(&widths, 50.0, 10.0), 1);
    }
}
