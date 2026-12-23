//! The tab strip: underlined like the page tabs, on one line, with what does not
//! fit under "More".

use rune::{Color, El, Tx, col, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use super::{Tab, instances_model, load};
use crate::i18n;
use crate::state::State;

const MORE: &str = "group-tabs-more";
/// How many stay on the dock's line.
const DOCKED: usize = 4;
const PAD: f32 = 7.0;
const GAP: f32 = 2.0;

struct Item {
    /// `None` opens the visit history.
    tab: Option<Tab>,
    key: &'static str,
    name: String,
}

fn items(s: &State) -> Vec<Item> {
    let rooms = instances_model::of_group(s).len();
    let display = i18n::display;
    let all = [
        (Some(Tab::Info), "info", display("dialog.group.overview.header")),
        (Some(Tab::Instances), "instances", i18n::display("dialog.group.info.instances")),
        (Some(Tab::Events), "events", i18n::display("dialog.group.events.header")),
        (Some(Tab::Posts), "posts", display("dialog.group.posts.header")),
        (Some(Tab::Members), "members", display("dialog.group.members.header")),
        (Some(Tab::Gallery), "gallery", i18n::display("dialog.group.gallery.header")),
        (Some(Tab::Store), "store", display("economy.store_header")),
        (None, "history", display("dialog.previous_instances.header")),
        (Some(Tab::Json), "json", display("dialog.group.json.header")),
    ];
    all.into_iter()
        .filter(|(tab, ..)| tab.is_none_or(|tab| load::has_tab(s, tab)))
        .map(|(tab, key, name)| {
            let name = if tab == Some(Tab::Instances) { format!("{name} {rooms}") } else { name };
            Item { tab, key, name }
        })
        .collect()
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
    letters + PAD * 2.0
}

/// How many of `widths` go on a line of `room`, leaving space for "More" when
/// some do not.
pub fn fitting(widths: &[f32], more: f32, room: f32) -> usize {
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

fn underlined(k: &Kit, key: &str, name: &str, on: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let line = if on { k.c.text_accent } else { Color::TRANSPARENT };
    col()
        .key(key.to_owned())
        .role("tab")
        .focus_selected(on)
        .label(name.to_owned())
        .h(34.0)
        .px(PAD)
        .justify_center()
        .border_sides([0.0, 0.0, 2.0, 0.0], line)
        .on_press_tx(press)
        .child(
            text(name.to_owned())
                .font(if on { k.ty.ui_medium } else { k.ty.ui })
                .color(if on { k.c.text_base } else { k.c.text_muted }),
        )
}

fn choose(s: &mut State, tab: Option<Tab>, tx: &mut Tx) {
    s.ui.open = None;
    match tab {
        Some(tab) => load::show(s, tab, tx),
        None => {
            let id = s.features.groupview.id.clone();
            let name = super::model::str_of(&s.features.groupview.profile, "name").to_owned();
            crate::features::invites::previous_instances(s, crate::entitydialog::Kind::Group, &id, &name, tx);
        }
    }
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool, pad: f32) -> El {
    let open = s.features.groupview.tab;
    let mut line = items(s);
    let mut rest = if wide || line.len() <= DOCKED { Vec::new() } else { line.split_off(DOCKED) };
    let more = i18n::display("accessibility.more");
    let widths: Vec<f32> = line.iter().map(|item| width_of(&item.name)).collect();
    // Before the first layout the narrowest window is assumed.
    let measured = s.features.groupview.strip_width;
    let room = if measured > 0.0 { measured } else if wide { 340.0 } else { 290.0 };
    let shown = if rest.is_empty() {
        fitting(&widths, width_of(&more) + 40.0, room)
    } else {
        // "More" is there already, so it always needs its space.
        let mut forced = widths.clone();
        forced.push(room);
        fitting(&forced, width_of(&more), room).min(widths.len())
    };
    rest.splice(0..0, line.split_off(shown.max(1).min(line.len())));
    let hidden = rest.iter().find(|item| item.tab == Some(open)).map(|item| item.name.clone());
    let mut tabs: Vec<El> = line
        .into_iter()
        .map(|item| {
            let tab = item.tab;
            underlined(k, &format!("group-tab-{}", item.key), &item.name, tab == Some(open), move |s, tx| {
                choose(s, tab, tx);
            })
        })
        .collect();
    if !rest.is_empty() {
        // The wide line says which tab is open; the dock's says it underneath.
        let name = hidden.clone().filter(|_| wide).unwrap_or(more);
        let trigger = underlined(k, "group-tab-more", &name, hidden.is_some(), |s, _| s.ui.toggle(MORE));
        let mut menu = Menu::new(MORE)
            .trigger(trigger)
            .open(s.ui.is_open(MORE))
            .on_close(|s: &mut State| s.ui.open = None);
        for item in rest {
            let tab = item.tab;
            let entry = MenuItem::new(item.name).checked(tab == Some(open));
            menu = menu.item(entry.on_select_tx(move |s: &mut State, tx| choose(s, tab, tx)));
        }
        tabs.push(menu.build(k, layer));
    }
    let line = row()
        .key("group-tab-line")
        .role("tablist")
        .focus_group()
        .w_full()
        .gap(GAP)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .on_layout(|s: &mut State, rect| s.features.groupview.strip_width = rect[2])
        .children(tabs);
    let title = hidden
        .filter(|_| !wide)
        .map(|name| text(name).font(k.ty.ui_medium).color(k.c.text_base));
    col().w_full().px(pad).pb(10.0).gap(8.0).child(line).children(title)
}
