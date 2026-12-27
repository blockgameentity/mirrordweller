//! A phone's navigation: the places used most, and a menu with the others.

use rune::{El, Icon, col, el, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem, Placement};

use super::unseen;
use crate::i18n;
use crate::section::Section;
use crate::shell::{go, panel};
use crate::state::{Route, State};
use crate::ui::icons;

/// What fits under a thumb with its name.
const SHOWN: [Section; 4] = [Section::Now, Section::Timeline, Section::People, Section::Worlds];
const MENU: &str = "nav-more";
/// How tall the bar is.
pub(in crate::shell) const BOTTOM_BAR: f32 = 56.0;

fn has_news(s: &State, section: Section) -> bool {
    section.tabs().iter().any(|tab| {
        crate::nav::DEFINITIONS.iter().any(|d| d.route == Some(tab.route) && unseen(s, d.key))
    })
}

/// Coming back to a section returns to the page last used there.
fn last_page(s: &State, section: Section) -> Route {
    s.ui.last_in_section.get(&section).copied().unwrap_or(section.tabs()[0].route)
}

pub(in crate::shell) fn bottom_bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let page = !panel::among_friends(s);
    let now = Section::of(s.route);
    let mut items: Vec<El> = SHOWN
        .into_iter()
        .map(|section| {
            let on = page && now == Some(section);
            entry(k, section.key(), section.icon(), &section.label(), on, has_news(s, section))
                .on_press_tx(move |s: &mut State, tx| go(s, last_page(s, section), tx))
        })
        .collect();
    let others = || Section::ALL.into_iter().filter(|section| !SHOWN.contains(section));
    let settings = matches!(s.route, Route::Settings | Route::Themes);
    let on = page && (settings || others().any(|section| now == Some(section)));
    let news = others().any(|section| has_news(s, section));
    let more = entry(k, "nav-more-button", &icons::ELLIPSIS, &i18n::display("accessibility.more"), on, news)
        .on_press(|s: &mut State| s.ui.toggle(MENU));
    let mut menu = Menu::new(MENU)
        .trigger(more)
        .placement(Placement::TopEnd)
        .min_width(200.0)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);
    for section in others() {
        let mut item = MenuItem::new(section.label())
            .key(section.key())
            .icon(section.icon())
            .on_select_tx(move |s: &mut State, tx| go(s, last_page(s, section), tx));
        if has_news(s, section) {
            item = item.badge("•");
        }
        menu = menu.item(item);
    }
    menu = menu.separator().item(
        MenuItem::new(i18n::display("common.settings"))
            .key("nav-settings")
            .icon(&icons::SETTINGS)
            .on_select_tx(|s: &mut State, tx| go(s, Route::Settings, tx)),
    );
    items.push(menu.build(k, layer).grow(1.0));
    row()
        .key("sidebar")
        .role("navigation")
        .w_full()
        .h(BOTTOM_BAR)
        .px(4.0)
        .items_center()
        .fill(k.c.bg_deep)
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted)
        .children(items)
}

/// One place. All are as wide as each other unless a name needs more, so that a
/// long one is not cut while the short ones beside it have room to spare.
fn entry(k: &Kit, key: &str, glyph: &'static Icon, label: &str, on: bool, dot: bool) -> El {
    let badge = dot.then(|| {
        el().pin(Some(2.0), None, Some(14.0), None)
            .size(6.0, 6.0)
            .radius(3.0)
            .fill(k.c.text_accent)
    });
    let (picture, words) =
        if on { (k.c.text_accent, k.c.text_base) } else { (k.c.icon_muted, k.c.text_muted) };
    col()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .grow(1.0)
        .px(2.0)
        .h(48.0)
        .gap(2.0)
        .center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .child(
            el().w(48.0)
                .h(22.0)
                .center()
                .radius(11.0)
                .fill(if on { k.c.surface_raised } else { rune::Color::TRANSPARENT })
                .child(icon(glyph, 18.0).color(picture))
                .children(badge),
        )
        .child(text(label.to_owned()).font(k.ty.small).color(words).nowrap())
}
