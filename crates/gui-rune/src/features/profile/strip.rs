//! The tab strip: underlined like the page tabs, on one line, with what does not
//! fit under "More".

use rune::{Color, El, Tx, col, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use super::lists::{self, Tab};
use super::load::is_me;
use super::tabs::label;
use crate::i18n;
use crate::state::State;

const MORE: &str = "profile-tabs-more";
/// The dock shows these; the rest are under "More" whatever its width.
const DOCKED: [Tab; 4] = [Tab::Info, Tab::Mutual, Tab::Groups, Tab::Activity];
const PAD: f32 = 7.0;
const GAP: f32 = 2.0;

/// An estimate, a little generous, so that a tab never gets cut off.
pub(super) fn width_of(name: &str) -> f32 {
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
    letters + PAD * 2.0
}

/// How many of `widths` go on a line of `room`, leaving space for "More" when
/// some do not.
pub(super) fn fitting(widths: &[f32], more: f32, room: f32) -> usize {
    let all: f32 = widths.iter().map(|w| w + GAP).sum();
    if all <= room + GAP {
        return widths.len();
    }
    let mut used = more;
    widths
        .iter()
        .take_while(|width| {
            used += *width + GAP;
            used <= room
        })
        .count()
}

fn counted(s: &State, tab: Tab, name: String) -> String {
    match s.features.profile.lists.count(tab) {
        Some(count) => format!("{name} {count}"),
        None => name,
    }
}

fn underlined(
    k: &Kit,
    key: &str,
    name: String,
    on: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let line = if on { k.c.text_accent } else { Color::TRANSPARENT };
    col()
        .key(key.to_owned())
        .role("tab")
        .focus_selected(on)
        .label(name.clone())
        .h(34.0)
        .px(PAD)
        .justify_center()
        .border_sides([0.0, 0.0, 2.0, 0.0], line)
        .on_press_tx(press)
        .child(
            text(name)
                .font(if on { k.ty.ui_medium } else { k.ty.ui })
                .color(if on { k.c.text_base } else { k.c.text_muted }),
        )
}

/// The line's name for `tab`. The dock is short of room: it says "Mutual", and
/// only the open tab carries its count.
fn name_on_line(s: &State, tab: Tab, open: Tab, wide: bool) -> String {
    let name = match tab {
        Tab::Mutual if !wide => i18n::t("ui.profile.mutual", "Mutual"),
        _ => label(tab),
    };
    if wide || tab == open { counted(s, tab, name) } else { name }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let open = lists::current(s);
    let offered = lists::offered(is_me(s), lists::opted_out(s));
    let (line, mut rest): (Vec<Tab>, Vec<Tab>) =
        offered.into_iter().partition(|tab| wide || DOCKED.contains(tab));
    let names: Vec<String> = line.iter().map(|tab| name_on_line(s, *tab, open, wide)).collect();
    let widths: Vec<f32> = names.iter().map(|name| width_of(name)).collect();
    let more = i18n::display("accessibility.more");
    // Before the first layout the narrowest window is assumed.
    let measured = s.features.profile.strip_width;
    let room = if measured > 0.0 { measured } else if wide { 600.0 } else { 292.0 };
    // "More" takes the name of the open tab when that one is inside it.
    let longest = rest.iter().chain(&line).map(|t| width_of(&label(*t))).fold(0.0, f32::max);
    let reserve = if wide { longest } else { width_of(&more) };
    let shown = if rest.is_empty() {
        fitting(&widths, reserve, room)
    } else {
        // Something is under "More" already, so it always needs its space.
        let mut forced = widths.clone();
        forced.push(room);
        fitting(&forced, reserve, room).min(widths.len())
    };
    rest.splice(0..0, line[shown..].iter().copied());
    let hidden = rest.contains(&open);
    let mut tabs: Vec<El> = line
        .iter()
        .zip(names)
        .take(shown)
        .map(|(&tab, name)| {
            underlined(k, &format!("tab-{}", tab.key()), name, tab == open, move |s, tx| {
                lists::choose(s, tab, tx);
            })
        })
        .collect();
    if !rest.is_empty() {
        let name = if hidden && wide { label(open) } else { more };
        let trigger = underlined(k, "tab-more", name, hidden, |s, _| s.ui.toggle(MORE));
        let mut menu = Menu::new(MORE)
            .trigger(trigger)
            .open(s.ui.is_open(MORE))
            .on_close(|s: &mut State| s.ui.open = None);
        for tab in rest {
            let item = MenuItem::new(counted(s, tab, label(tab))).checked(tab == open);
            menu = menu.item(item.on_select_tx(move |s: &mut State, tx| {
                s.ui.open = None;
                lists::choose(s, tab, tx);
            }));
        }
        tabs.push(menu.build(k, layer));
    }
    let line = row()
        .key("tab-line")
        .role("tablist")
        .focus_group()
        .w_full()
        .gap(GAP)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .on_layout(|s: &mut State, rect| s.features.profile.strip_width = rect[2])
        .children(tabs);
    // The dock's "More" keeps its short name, so say here which tab is open.
    let title = (hidden && !wide).then(|| {
        text(counted(s, open, label(open))).font(k.ty.ui_medium).color(k.c.text_base)
    });
    col().key("tabs").w_full().gap(8.0).child(line).children(title)
}
