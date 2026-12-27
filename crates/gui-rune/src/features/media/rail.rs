//! The folder list, the folder menu and the header above the pictures.

const RAIL: f32 = 208.0;

use super::browse::choose;
use rune::{El, Tx, col, el, row, spacer, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem};
use super::model::{self, FAVORITES, PEOPLE, TIMELINE, WORLDS};
use super::state::Density;
use super::{actions, load};
use crate::i18n::{self, display};
use crate::state::State;
use crate::ui::icons;

pub fn special(s: &State) -> [(&'static str, &'static rune::Icon, String, usize); 4] {
    let library = &s.features.media.library;
    let total = library.tree.as_ref().map_or(0, |tree| {
        let root = tree.folders.iter().find(|folder| folder.path == tree.root_path);
        root.map_or(0, |folder| folder.total_image_count as usize)
    });
    [
        (TIMELINE, &icons::HISTORY, display("dialog.screenshot_metadata.timeline"), total),
        (
            FAVORITES,
            &icons::STAR,
            display("dialog.screenshot_metadata.favorites"),
            library.favorites.images.len(),
        ),
        (WORLDS, &icons::GLOBE, display("dialog.screenshot_metadata.worlds"), library.worlds.len()),
        (PEOPLE, &icons::USERS, display("dialog.screenshot_metadata.people"), library.people.len()),
    ]
}

#[allow(clippy::too_many_arguments)]
fn rail_row(
    k: &Kit,
    key: &str,
    label: String,
    picture: &'static rune::Icon,
    count: usize,
    depth: usize,
    on: bool,
    lead: El,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let mut line = row()
        .key(key.to_owned())
        .role("button")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .h(28.0)
        .gap(6.0)
        .pl(4.0 + depth as f32 * 12.0)
        .pr(8.0)
        .radius(6.0)
        .items_center()
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(lead)
        .child(rune::icon(picture, 14.0).color(k.c.icon_muted))
        .child(
            text(label)
                .font(k.ty.ui)
                .color(if on { k.c.text_base } else { k.c.text_muted })
                .truncate()
                .grow(1.0)
                .shrink(),
        );
    if count > 0 {
        line = line.child(text(crate::i18n::number(count)).font(k.ty.small).color(k.c.text_faint));
    }
    if on {
        line = line.fill(k.c.surface_raised);
    }
    line
}

pub fn rail(s: &State, k: &Kit) -> El {
    let library = &s.features.media.library;
    let mut list = col()
        .key("media-folders")
        .label(display("dialog.screenshot_metadata.folders"))
        .w(RAIL)
        .h_full()
        .pl(12.0)
        .pr(8.0)
        .pb(12.0)
        .gap(1.0)
        .scroll(rune::ScrollSpec::default());
    for (id, picture, label, count) in special(s) {
        let on = library.folder == id;
        list = list.child(rail_row(
            k,
            &format!("folder{id}"),
            label,
            picture,
            count,
            0,
            on,
            el().w(14.0),
            move |s: &mut State, _| choose(s, id),
        ));
    }
    let heading = if library.scanning {
        display("dialog.screenshot_metadata.scanning")
    } else {
        display("dialog.screenshot_metadata.folders")
    };
    list = list.child(
        text(heading).font(k.ty.small_medium).color(k.c.text_faint).pt(12.0).pb(4.0).pl(4.0),
    );
    let Some(tree) = &library.tree else { return list };
    for folder in model::folder_rows(tree, &library.folder, &library.toggled) {
        let path = folder.path.clone();
        let toggle = folder.path.clone();
        let chevron = if !folder.expandable {
            el().w(14.0)
        } else {
            let glyph =
                if folder.open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
            el().key(format!("fold-{}", folder.path))
                .size(14.0, 20.0)
                .center()
                .role("button")
                .label(folder.name.clone())
                .on_press(move |s: &mut State| flip(s, &toggle))
                .child(rune::icon(glyph, 12.0).color(k.c.icon_faint))
        };
        let label = if folder.year {
            i18n::display_with("dialog.screenshot_metadata.year_group", &[("year", &folder.name)])
        } else {
            folder.name.clone()
        };
        let year = folder.year;
        list = list.child(rail_row(
            k,
            &format!("folder-{}", folder.path),
            label,
            if year { &icons::CALENDAR } else { &icons::FOLDER },
            folder.count as usize,
            folder.depth,
            library.folder == folder.path,
            chevron,
            move |s: &mut State, _| {
                if year {
                    flip(s, &path);
                } else {
                    choose(s, &path);
                }
            },
        ));
    }
    list
}

fn flip(s: &mut State, path: &str) {
    let toggled = &mut s.features.media.library.toggled;
    if !toggled.remove(path) {
        toggled.insert(path.to_owned());
    }
}

/// The folder list as a menu, where there is no room for the rail.
pub fn folder_menu(s: &State, k: &Kit, layer: &mut Vec<El>, title: &str) -> El {
    const ID: &str = "media-folder-menu";
    let library = &s.features.media.library;
    let trigger = Button::new(title.to_owned())
        .icon(&icons::FOLDER)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut State| s.ui.toggle(ID))
        .build(k)
        .key(ID);
    let mut menu = Menu::new(ID)
        .trigger(trigger)
        .open(s.ui.is_open(ID))
        .on_close(|s: &mut State| s.ui.open = None);
    for (id, _, label, _) in special(s) {
        menu = menu.item(
            MenuItem::new(label)
                .checked(library.folder == id)
                .on_select(move |s: &mut State| choose(s, id)),
        );
    }
    menu = menu.separator();
    if let Some(tree) = &library.tree {
        for folder in tree.folders.iter().filter(|folder| folder.image_count > 0) {
            let path = folder.path.clone();
            menu = menu.item(
                MenuItem::new(folder.name.clone())
                    .checked(library.folder == folder.path)
                    .on_select(move |s: &mut State| choose(s, &path)),
            );
        }
    }
    menu.build(k, layer)
}

pub fn header(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> El {
    let media = &s.features.media;
    let library = &media.library;
    let folder = library.folder.as_str();
    let count = media.grid.shown.len();
    let (title, subtitle) = match folder {
        FAVORITES => (
            display("dialog.screenshot_metadata.favorites"),
            if library.favorites.missing > 0 {
                super::pictures::counted(
                    "dialog.screenshot_metadata.favorites_missing",
                    library.favorites.missing as usize,
                )
            } else {
                String::new()
            },
        ),
        TIMELINE => (
            display("dialog.screenshot_metadata.timeline"),
            display("dialog.screenshot_metadata.timeline_description"),
        ),
        WORLDS => (
            display("dialog.screenshot_metadata.worlds"),
            display("dialog.screenshot_metadata.worlds_description"),
        ),
        PEOPLE => (
            display("dialog.screenshot_metadata.people"),
            display("dialog.screenshot_metadata.people_description"),
        ),
        path => (
            if path.is_empty() {
                display("dialog.screenshot_metadata.gallery")
            } else {
                model::file_name(path).to_owned()
            },
            path.to_owned(),
        ),
    };
    let counted = match folder {
        WORLDS => super::pictures::counted("dialog.screenshot_metadata.world_album_count", library.worlds.len()),
        PEOPLE => super::pictures::counted("dialog.screenshot_metadata.people_album_count", library.people.len()),
        _ => super::pictures::counted("dialog.screenshot_metadata.image_count", count),
    };
    let mut line = row().key("media-header").w_full().px(crate::ui::edge()).pb(8.0).gap(8.0).items_center();
    if narrow {
        line = line.child(folder_menu(s, k, layer, &title)).child(spacer());
    } else {
        line = line.child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(text(title).font(k.ty.body_medium).color(k.c.text_base).truncate())
                .child(text(subtitle).font(k.ty.small).color(k.c.text_faint).truncate()),
        );
    }
    line = line.child(text(counted).font(k.ty.small).color(k.c.text_muted));
    if folder == FAVORITES && library.favorites.missing > 0 {
        line = line.child(
            Button::new(display("dialog.screenshot_metadata.forget_missing_favorites"))
                .icon(&icons::TRASH2)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(actions::confirm_forget_missing)
                .build(k)
                .key("media-forget"),
        );
    }
    if folder != WORLDS && folder != PEOPLE {
        // Nothing to pick from: the page itself says that there are no pictures.
        line = line.children((count > 0).then(|| {
            Button::new(display("dialog.screenshot_metadata.feeling_lucky"))
                .icon(&icons::ROCKET)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(actions::lucky)
                .build(k)
                .key("media-lucky")
        }));
        line = line.child(view_menu(s, k, layer));
    }
    line
}

/// Grid size and order.
fn view_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    const ID: &str = "media-view";
    let library = &s.features.media.library;
    let label = display("dialog.screenshot_metadata.grid_density");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .label(label.clone())
        .help(label)
        .variant(IconButtonVariant::Ghost)
        .on_press(|s: &mut State| s.ui.toggle(ID))
        .build(k)
        .key(ID);
    let mut menu = Menu::new(ID)
        .trigger(trigger)
        .open(s.ui.is_open(ID))
        .on_close(|s: &mut State| s.ui.open = None);
    for density in Density::ALL {
        let name = format!("dialog.gallery_icons.density_options.{}", density.key());
        menu = menu.item(
            MenuItem::new(display(&name))
                .checked(library.density == density)
                .on_select(move |s: &mut State| {
                    s.ui.open = None;
                    s.features.media.library.density = density;
                    load::save_storage(s, load::DENSITY_KEY, density.key().to_owned());
                    super::refresh(s);
                }),
        );
    }
    menu = menu.separator();
    for (oldest, key, stored) in [
        (false, "dialog.screenshot_metadata.sort_options.captured_desc", "captured-desc"),
        (true, "dialog.screenshot_metadata.sort_options.captured_asc", "captured-asc"),
    ] {
        menu = menu.item(
            MenuItem::new(display(key))
                .checked(library.oldest_first == oldest)
                .on_select(move |s: &mut State| {
                    s.ui.open = None;
                    s.features.media.library.oldest_first = oldest;
                    load::save_storage(s, load::SORT_KEY, stored.to_owned());
                    super::refresh(s);
                }),
        );
    }
    menu.build(k, layer)
}
