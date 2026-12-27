//! The view switch, segments, search and view options.

use rune::{El, Tx, col, row, spacer, text};
use rune_kit::{Kit, Menu, MenuItem, SegmentedControl, TextInput};

use super::model::Segment;
use crate::features::now::parts::icon_button;
use crate::features::now::prefs::{self, Density};
use crate::i18n;
use crate::section::Section;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

const OPTIONS: &str = "now-options";

/// Below this the segments take a line of their own.
const ONE_LINE: f32 = 960.0;

/// What is shown and how, on as few lines as fit.
pub fn bar(s: &State, k: &Kit, layer: &mut Vec<El>, width: f32, counts: [usize; 6]) -> El {
    let narrow = width < 520.0;
    let chips = chips(s, k, counts);
    if width >= ONE_LINE {
        let chips = chips.map(|chips| row().key("now-segments").gap(6.0).items_center().children(chips));
        return view_bar(s, k, layer, chips, false);
    }
    let below = chips.map(|chips| ui::chip_bar("now-segments", chips));
    col().w_full().child(view_bar(s, k, layer, None, narrow)).children(below)
}

fn view_bar(s: &State, k: &Kit, layer: &mut Vec<El>, chips: Option<El>, narrow: bool) -> El {
    let worlds = s.features.now.prefs.worlds_view;
    let views = [i18n::display("side_panel.friends"), Section::Worlds.label()];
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
        .leading_icon(&icons::SEARCH)
        .placeholder(i18n::display("view.friends_locations.search_placeholder"))
        .label(i18n::display("view.friends_locations.search_placeholder"))
        .width(None)
        .on_edit(|s: &mut State| &mut s.features.now.places.search)
        .build(k)
        .key("now-search");
    if narrow {
        // Where a longer language leaves the search too little, both go to the next line.
        let rest = row().grow(1.0).w(0.0).min_w(150.0).gap(6.0).items_center();
        let search = search.grow(1.0).w(0.0).min_w(0.0);
        return ui::filter_bar([view, rest.child(search).child(options(s, k, layer))]).flex_wrap();
    }
    ui::filter_bar(
        std::iter::once(view)
            .chain(chips.map(|chips| chips.pl(8.0)))
            .chain([spacer(), search.w(240.0).shrink(), options(s, k, layer)]),
    )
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
    let open = s.ui.is_open(OPTIONS);
    let mut menu = Menu::new(OPTIONS)
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        let same = current.same_instance_in_online;
        let favorites = current.favorites_in_online;
        menu = menu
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
    }
    menu.build(k, layer)
}

fn segment_label(segment: Segment) -> String {
    // The web says "Same instance", which reads as "in my instance".
    if segment == Segment::SameInstance {
        return i18n::t("ui.now.together", "Together");
    }
    if segment == Segment::Groups {
        return i18n::display("side_panel.groups");
    }
    i18n::display(&format!("view.friends_locations.{}", segment.key()))
}

/// The segments with their counts; the worlds view has none.
fn chips(s: &State, k: &Kit, counts: [usize; 6]) -> Option<Vec<El>> {
    if s.features.now.prefs.worlds_view {
        return None;
    }
    let current = s.features.now.places.segment;
    let roster = s.store.roster.known();
    let favorites = matches!(s.store.favorites.load, Load::Ready | Load::Failed(_));
    let groups = crate::shell::groups_known(s);
    let chips = Segment::ALL.into_iter().zip(counts).map(|(segment, count)| {
        let label = segment_label(segment);
        // A nought is only told once it is known to be one.
        let known = roster
            && match segment {
                Segment::Favorite => count > 0 || favorites,
                Segment::Groups => count > 0 || groups,
                _ => true,
            };
        let label = if known { format!("{label} {count}") } else { label };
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
    Some(chips.chain(note).collect())
}
