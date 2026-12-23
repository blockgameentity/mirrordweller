//! The view switch, segments, search and view options.

use rune::{El, Tx, col, row, spacer, text};
use rune_kit::{Kit, Menu, MenuItem, SegmentedControl, TextInput};

use super::model::Segment;
use super::rows;
use crate::features::now::parts::icon_button;
use crate::features::now::prefs::{self, Density};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const OPTIONS: &str = "now-options";

pub fn view_bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let worlds = s.features.now.prefs.worlds_view;
    let views = [
        i18n::display("view.friends_locations.view_people"),
        i18n::display("view.friends_locations.view_worlds"),
    ];
    let view = SegmentedControl::new(&views, Some(usize::from(worlds)))
        .label(i18n::display("view.feed.toolbar.view_label"))
        .fit()
        .on_pick(|s: &mut State, at, tx: &mut Tx| {
            prefs::set_worlds_view(s, at == 1);
            crate::features::now::refresh(s, tx);
        })
        .build(k)
        .key("now-view");
    let search = TextInput::new(&s.features.now.places.search)
        .placeholder(i18n::display("view.friends_locations.search_placeholder"))
        .label(i18n::display("view.friends_locations.search_placeholder"))
        .on_edit(|s: &mut State| &mut s.features.now.places.search)
        .build(k)
        .key("now-search");
    ui::filter_bar([
        view,
        spacer(),
        search.w(240.0).shrink(),
        options(s, k, layer),
    ])
}

fn item(label: String, on: bool, act: impl Fn(&mut State) + 'static) -> MenuItem {
    MenuItem::new(label).checked(on).on_select(move |s: &mut State| {
        s.ui.open = None;
        act(s);
    })
}

fn options(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let current = &s.features.now.prefs;
    let label = i18n::display("common.actions.view_options");
    let trigger = icon_button(k, "now-options-button", &icons::SLIDERS_HORIZONTAL, &label, |s, _| {
        s.ui.toggle(OPTIONS);
    });
    let same = current.same_instance_in_online;
    let favorites = current.favorites_in_online;
    let mut menu = Menu::new(OPTIONS)
        .trigger(trigger)
        .open(s.ui.is_open(OPTIONS))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(item(
            i18n::t("ui.now.together_in_online", "Show Together in Online"),
            same,
            move |s| prefs::set_same_instance(s, !same),
        ))
        .item(item(
            i18n::display("view.friends_locations.show_favorites_in_online"),
            favorites,
            move |s| prefs::set_favorites_in_online(s, !favorites),
        ))
        .separator()
        .group_label(i18n::display("view.friends_locations.density"));
    for density in Density::ALL {
        let name = i18n::display(&format!(
            "view.friends_locations.density_options.{}",
            density.key()
        ));
        menu = menu.item(item(name, current.density == density, move |s| {
            prefs::set_density(s, density);
        }));
    }
    menu.build(k, layer)
}

fn segment_label(segment: Segment) -> String {
    // The web says "Same instance", which reads as "in my instance".
    if segment == Segment::SameInstance {
        return i18n::t("ui.now.together", "Together");
    }
    i18n::display(&format!("view.friends_locations.{}", segment.key()))
}

/// The segments with their counts; the worlds view has none.
pub fn chips(s: &State, k: &Kit) -> Option<El> {
    if s.features.now.prefs.worlds_view {
        return None;
    }
    let counts = rows::counts(s);
    let current = s.features.now.places.segment;
    let chips = Segment::ALL.into_iter().zip(counts).map(|(segment, count)| {
        let label = format!("{} {count}", segment_label(segment));
        ui::chip(k, &format!("segment-{}", segment.key()), &label, current == segment, move |s, _| {
            s.features.now.places.segment = segment;
        })
    });
    let searching = !s.features.now.places.search.text.as_str().trim().is_empty();
    let note = searching.then(|| {
        text(i18n::t("ui.now.searching_all", "Searching all friends"))
            .font(k.ty.small)
            .color(k.c.text_faint)
    });
    Some(col().w_full().child(row().w_full().px(20.0).pb(8.0).gap(6.0).clip_rounded(0.0).children(chips).children(note)))
}
