//! The one-line "detail" of an entry, for the table and the columns.

use rune::{El, el, row, text};
use rune_kit::Kit;

use super::super::avatar;
use super::super::kind::Kind;
use super::super::row::Row;
use super::sentence;
use crate::searchpage::replace_bio_symbols;
use crate::state::State;
use crate::ui;

pub fn kind_icon(kind: Option<Kind>) -> &'static rune::Icon {
    use crate::ui::icons;
    match kind {
        Some(Kind::Gps) => &icons::MAP_PIN,
        Some(Kind::Online) => &icons::LOG_IN,
        Some(Kind::Offline) => &icons::LOG_OUT,
        Some(Kind::Status) => &icons::PENCIL,
        Some(Kind::Avatar) => &icons::PERSON_STANDING,
        _ => &icons::FILE_TEXT,
    }
}

fn line(k: &Kit, value: String) -> El {
    text(value).font(k.ty.ui).color(k.c.text_muted).truncate().grow(1.0).w(0.0)
}

fn dot(status: &str) -> El {
    el().size(8.0, 8.0).radius(4.0).fill(ui::status_color(status))
}

pub fn build(s: &State, k: &Kit, item: &Row, slot: &str) -> El {
    let base = row().gap(6.0).items_center().w_full().min_w(0.0);
    match item.kind {
        Some(Kind::Gps | Kind::Online | Kind::Offline) => {
            let location = item.shown_location().to_owned();
            if location.is_empty() {
                return base.child(line(k, "-".to_owned()));
            }
            let name = sentence::place(s, item, &location);
            let world = item.world_name.clone();
            base.child(
                line(k, name.clone())
                    .key(format!("feed-{slot}-place-{}", item.id()))
                    .color(k.c.text_base)
                    .role("button")
                    .label(name)
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| {
                        super::super::actions::open_world(s, &location, &world, tx);
                    }),
            )
        }
        Some(Kind::Status) => {
            let changed = item.status != item.previous_status && !item.previous_status.is_empty();
            let shown = if item.status_description.is_empty() {
                sentence::status_name(&item.status)
            } else {
                item.status_description.clone()
            };
            base.children(changed.then(|| dot(&item.previous_status)))
                .children(changed.then(|| {
                    rune::icon(&crate::ui::icons::ARROW_RIGHT, 12.0).color(k.c.icon_faint)
                }))
                .child(dot(&item.status))
                .child(line(k, shown))
        }
        Some(Kind::Avatar) => {
            let name = avatar::label(s, &item.avatar_name, &item.image_url);
            let opened = item.clone();
            base.child(
                line(k, name.clone())
                    .key(format!("feed-{slot}-avatar-{}", item.id()))
                    .color(k.c.text_base)
                    .role("button")
                    .label(name)
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| avatar::open(s, &opened, false, tx)),
            )
        }
        Some(Kind::Bio) => {
            let bio = replace_bio_symbols(&item.bio).replace('\n', " ");
            base.child(line(k, bio))
        }
        None => base,
    }
}
