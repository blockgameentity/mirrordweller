//! The buttons beside the page title: picture size, refresh and redeem.

use rune::{El, row, text};
use rune_kit::{Button, IconButton, Kit, Menu, MenuItem, Spinner};

use super::load;
use super::state::Place;
use crate::gallery::Tab;
use crate::i18n::display;
use crate::inventory::{DENSITY_OPTIONS, Density, sanitize_density};
use crate::state::State;
use crate::ui::icons;

fn set_density(s: &mut State, stock: bool, density: Density) {
    let (key, slot) = if stock {
        (load::STOCK_DENSITY_KEY, &mut s.features.gallery.stock_density)
    } else {
        (load::DENSITY_KEY, &mut s.features.gallery.density)
    };
    *slot = density;
    if let Some(host) = s.backend.host() {
        host.storage_set(key.to_owned(), density.key().to_owned());
    }
    for shelf in s.features.gallery.shelves.values_mut() {
        shelf.version += 1;
    }
}

/// Buttons beside the page title.
pub fn header(s: &State, k: &Kit, layer: &mut Vec<El>, place: Place) -> Vec<El> {
    const ID: &str = "gallery-density";
    let stock = matches!(place, Place::Stock(..));
    let current = if stock { s.features.gallery.stock_density } else { s.features.gallery.density };
    let mut out = Vec::new();
    if let Some(key) = &s.features.gallery.uploading {
        out.push(row().gap(6.0).items_center().child(Spinner::new().build(k)).child(
            text(format!("{} {key}", display("message.upload.loading")))
                .font(k.ty.small)
                .color(k.c.text_muted),
        ));
    }
    let label = display("dialog.gallery_icons.grid_density");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL).variant(rune_kit::IconButtonVariant::GhostMuted).label(label.clone())
        .help(label)
        .on_press(|s: &mut State| s.ui.toggle(ID))
        .build(k)
        .key("density-button");
    let mut menu = Menu::new(ID)
        .trigger(trigger)
        .open(s.ui.is_open(ID))
        .on_close(|s: &mut State| s.ui.open = None);
    for (value, key) in DENSITY_OPTIONS {
        let density = sanitize_density(Some(value));
        menu = menu.item(MenuItem::new(display(key)).checked(density == current).on_select(
            move |s: &mut State| {
                s.ui.open = None;
                set_density(s, stock, density);
            },
        ));
    }
    out.push(menu.build(k, layer));
    let refresh = display("dialog.gallery_icons.refresh");
    out.push(
        IconButton::new(&icons::REFRESH_CW).variant(rune_kit::IconButtonVariant::GhostMuted).label(refresh.clone())
            .help(refresh)
            .on_press(move |s: &mut State| {
                match place {
                    Place::Files(_) => {
                        for tab in Tab::ORDER {
                            load::list(s, Place::Files(tab));
                        }
                        load::favorites(s);
                    }
                    Place::Stock(..) => load::list(s, place),
                }
                load::profile(s);
            })
            .build(k)
            .key("gallery-refresh"),
    );
    if stock {
        let label = display("dialog.gallery_icons.redeem");
        let open = |s: &mut State| s.features.gallery.redeem = Some(rune::TextEdit::new(String::new()));
        let redeem = if crate::ui::phone() {
            IconButton::new(&icons::GIFT)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(label.clone())
                .help(label)
                .on_press(open)
                .build(k)
        } else {
            Button::new(label).icon(&icons::GIFT).on_press(open).build(k)
        };
        out.push(redeem.key("gallery-redeem-open"));
    }
    out
}
