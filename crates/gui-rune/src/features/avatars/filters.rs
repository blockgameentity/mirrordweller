//! The bar's menus: filters, the grid's sort and card size.

use rune::{El, PointerPress};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem,
};
use rune_kit::SortDir;

use super::layout::{self, Density};
use super::model::{Filters, PlatformFilter, Release};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const FILTER: &str = "my-avatars-filter";
const SORT: &str = "my-avatars-sort";
const DENSITY: &str = "my-avatars-density";

fn filter(label: String, on: bool, set: impl Fn(&mut Filters) + 'static) -> MenuItem {
    MenuItem::new(label).checked(on).on_select(move |s: &mut State| {
        set(&mut s.features.avatars.filters);
        super::refilter(s);
    })
}

fn menu(s: &State, key: &str, trigger: El) -> Menu {
    Menu::new(key.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(key))
        .on_close(|s: &mut State| s.ui.open = None)
}

pub fn button(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slice = &s.features.avatars;
    let filters = &slice.filters;
    let count = filters.active();
    let label = if count == 0 {
        i18n::display("common.filter.label")
    } else {
        i18n::display_with("common.filter.label_count", &[("count", &count.to_string())])
    };
    let trigger = Button::new(label)
        .variant(if count == 0 { ButtonVariant::Ghost } else { ButtonVariant::Neutral })
        .control_size(ControlSize::Small)
        .on_press(|s: &mut State| s.ui.toggle(FILTER))
        .build(k)
        .key("my-avatars-filter-button")
        .shrink();
    let mut out = menu(s, FILTER, trigger)
        .group_label(i18n::display("view.my_avatars.label.visibility"));
    for (value, key) in [
        (Release::All, "view.search.avatar.all"),
        (Release::Public, "view.search.avatar.public"),
        (Release::Private, "view.search.avatar.private"),
    ] {
        out = out.item(
            filter(i18n::display(key), filters.release == value, move |f| f.release = value)
                .key(key),
        );
    }
    out = out
        .separator()
        .group_label(i18n::display("view.my_avatars.label.platform"));
    for (value, name) in [
        (PlatformFilter::All, None),
        (PlatformFilter::Pc, Some("PC")),
        (PlatformFilter::Android, Some("Android")),
        (PlatformFilter::Ios, Some("iOS")),
    ] {
        let label = name.map_or_else(|| i18n::display("view.search.avatar.all"), str::to_owned);
        out = out.item(
            filter(label, filters.platform == value, move |f| f.platform = value)
                .key(format!("platform-{}", name.unwrap_or("all"))),
        );
    }
    if !slice.tags.is_empty() {
        out = out.separator().group_label(i18n::display("dialog.avatar.info.tags"));
        for tag in &slice.tags {
            let value = tag.clone();
            out = out.item(
                filter(tag.clone(), filters.tags.contains(tag), move |f| {
                    if !f.tags.remove(&value) {
                        f.tags.insert(value.clone());
                    }
                })
                .key(format!("tag-{tag}")),
            );
        }
    }
    if count > 0 {
        out = out.separator().item(filter(
            i18n::display("view.my_avatars.action.clear_filters"),
            false,
            |f| *f = Filters::default(),
        ));
    }
    out.build(k, layer)
}

/// The grid sorts by four of the table's columns, each in its usual direction.
pub fn sort(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    const COLUMNS: [(&str, &str, bool); 4] = [
        ("name", "dialog.avatar.info.name", false),
        ("timeSpent", "dialog.avatar.info.time_spent", true),
        ("updated_at", "dialog.avatar.info.last_updated", true),
        ("created_at", "dialog.avatar.info.created_at", true),
    ];
    let current = layout::sort(&s.features.avatars.table.table).0.to_owned();
    let label = COLUMNS
        .iter()
        .find(|(id, _, _)| *id == current)
        .map_or_else(|| i18n::display("view.my_avatars.label.sort_by"), |it| i18n::display(it.1));
    let trigger = Button::new(label)
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut State| s.ui.toggle(SORT))
        .build(k)
        .key("my-avatars-sort-button")
        .help(i18n::display("view.my_avatars.label.sort_by"))
        .shrink();
    let mut out = menu(s, SORT, trigger);
    for (id, key, descending) in COLUMNS {
        out = out.item(
            MenuItem::new(i18n::display(key))
                .key(id)
                .checked(id == current)
                .on_select(move |s: &mut State| {
                    s.ui.open = None;
                    let direction =
                        if descending { SortDir::Descending } else { SortDir::Ascending };
                    s.features.avatars.table.table.set_sort(id, direction);
                    super::refilter(s);
                    layout::save_table(s);
                }),
        );
    }
    out.build(k, layer)
}

pub fn density(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = i18n::display("view.my_avatars.label.grid_density");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label.clone())
        .on_press_tx(|s: &mut State, _| s.ui.toggle(DENSITY))
        .build(k)
        .key("my-avatars-density-button")
        .shrink();
    let mut out = menu(s, DENSITY, trigger).group_label(label);
    for value in Density::ALL {
        let name = i18n::display(match value {
            Density::Standard => "view.my_avatars.label.grid_density_standard",
            Density::Compact => "view.my_avatars.label.grid_density_compact",
            Density::Dense => "view.my_avatars.label.grid_density_dense",
        });
        out = out.item(
            MenuItem::new(name)
                .key(value.key())
                .checked(s.features.avatars.density == value)
                .on_select(move |s: &mut State| {
                    s.ui.open = None;
                    layout::set_density(s, value);
                }),
        );
    }
    out.build(k, layer)
}

/// Where a menu opened from the keyboard lands.
#[must_use]
pub fn fallback_point() -> PointerPress {
    PointerPress { x: 240.0, y: 200.0 }
}
