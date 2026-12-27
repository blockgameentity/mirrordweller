//! What an open row shows: where from and to, the old and new status, avatar
//! pictures, or the changed words of a bio.

use rune::{El, Span, SurfaceFit, col, el, rich, row, text};
use rune_kit::{Dialog, Kit};

use super::super::actions;
use super::super::avatar;
use super::super::kind::Kind;
use super::super::row::Row;
use super::super::time;
use super::diff::{self, Mark};
use super::{marks, sentence};
use crate::features::worldview::hover_card;
use crate::searchpage::replace_bio_symbols;
use crate::state::State;
use crate::ui::icons;
use crate::{i18n, ui};

fn caption(k: &Kit, value: String) -> El {
    text(value).font(k.ty.small).color(k.c.text_faint)
}

/// A remote picture, or its placeholder while it loads.
fn picture(s: &State, k: &Kit, url: &str, w: f32, h: f32) -> El {
    let frame = el().size(w, h).radius(6.0).fill(k.c.surface_raised);
    if url.is_empty() {
        return frame;
    }
    match s.ui.images.get(&s.backend, url, w) {
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame,
    }
}

pub fn build(s: &State, k: &Kit, item: &Row) -> El {
    let body = match item.kind {
        Some(Kind::Gps) => places(s, k, item),
        Some(Kind::Status) => statuses(k, item),
        Some(Kind::Avatar) => avatars(s, k, item),
        Some(Kind::Bio) => bio(k, item),
        _ => el(),
    };
    col()
        .key(format!("feed-detail-{}", item.id()))
        .w_full()
        .pl(46.0)
        .pr(12.0)
        .pt(4.0)
        .pb(12.0)
        .child(body)
}

fn place_card(s: &State, k: &Kit, item: &Row, location: &str, title: String, slot: &str) -> El {
    let parsed = crate::location::parse_location(location);
    let hidden = marks::restricted(s, location);
    let world_id = if hidden { String::new() } else { parsed.world_id.clone() };
    let thumbnail = s.features.now.info.world(&world_id).map_or_else(String::new, |world| {
        if world.thumbnail.is_empty() { world.image.clone() } else { world.thumbnail.clone() }
    });
    let key = format!("{slot}-{}", item.id());
    let name = sentence::place(s, item, location);
    let quiet = sentence::instance(s, item, location);
    let (target, world) = (location.to_owned(), name.clone());
    let card = row()
        .role("button")
        .label(name.clone())
        .gap(8.0)
        .padding(4.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| actions::open_world(s, &target, &world, tx))
        .child(picture(s, k, &thumbnail, 72.0, 48.0))
        .child(
            col()
                .gap(2.0)
                .child(caption(k, title))
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .children(marks::before(s, k, location, &key))
                        .child(text(name).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().max_w(220.0))
                        .children(marks::after(s, k, location, &key)),
                )
                .children((!quiet.is_empty()).then(|| caption(k, quiet))),
        )
        ;
    hover_card(card, &format!("feed-place-{key}"), &world_id)
}

fn places(s: &State, k: &Kit, item: &Row) -> El {
    let previous = i18n::display("view.feed.label.previous_location");
    let current = i18n::display("view.feed.label.current_location");
    let stayed = item.time.filter(|ms| *ms > 0).map(|ms| {
        i18n::display_with("view.feed.label.stayed", &[("duration", &time::duration(ms))])
    });
    col()
        .gap(6.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(place_card(s, k, item, &item.previous_location, previous, "from"))
                .child(rune::icon(&icons::ARROW_RIGHT, 14.0).color(k.c.icon_faint))
                .child(place_card(s, k, item, &item.location, current, "to")),
        )
        .children(stayed.map(|stayed| caption(k, stayed)))
}

fn status_line(k: &Kit, status: &str, description: &str) -> El {
    let shown = if description.is_empty() {
        sentence::status_name(status)
    } else {
        description.to_owned()
    };
    row()
        .gap(6.0)
        .items_center()
        .child(el().size(8.0, 8.0).radius(4.0).fill(ui::status_color(status)))
        .child(text(shown).font(k.ty.ui).color(k.c.text_base).wrap_anywhere())
}

fn statuses(k: &Kit, item: &Row) -> El {
    let before = if item.previous_status.is_empty() { &item.status } else { &item.previous_status };
    col()
        .gap(4.0)
        .child(status_line(k, before, &item.previous_status_description))
        .child(rune::icon(&icons::ARROW_DOWN, 12.0).color(k.c.icon_faint))
        .child(status_line(k, &item.status, &item.status_description))
}

fn avatar_card(s: &State, k: &Kit, item: &Row, previous: bool) -> El {
    let (thumb, image, name, owner_hint, tags, title, slot) = if previous {
        (
            &item.previous_thumbnail_url,
            &item.previous_image_url,
            &item.previous_avatar_name,
            &item.previous_owner_id,
            &item.previous_avatar_tags,
            i18n::display("view.feed.label.previous_avatar"),
            "from",
        )
    } else {
        (
            &item.thumbnail_url,
            &item.image_url,
            &item.avatar_name,
            &item.owner_id,
            &item.avatar_tags,
            i18n::display("dialog.avatar.actions.current_avatar"),
            "to",
        )
    };
    let name = avatar::label(s, name, image);
    let small = if thumb.is_empty() { image } else { thumb };
    let large = if image.is_empty() { thumb.clone() } else { image.clone() };
    let own = !item.user_id.is_empty() && avatar::owner(s, owner_hint, image) == item.user_id;
    let tags = tags
        .iter()
        .map(|tag| tag.strip_prefix("content_").unwrap_or(tag).to_owned())
        .collect::<Vec<_>>()
        .join(", ");
    let shown = (name.clone(), large);
    let face = picture(s, k, small, 112.0, 84.0)
        .key(format!("feed-avatar-picture-{slot}-{}", item.id()))
        .role("button")
        .label(name.clone())
        .on_press(move |s: &mut State| {
            if !shown.1.is_empty() {
                s.features.feed.preview = Some(shown.clone());
            }
        });
    let opened = item.clone();
    let link = row()
        .key(format!("feed-avatar-name-{slot}-{}", item.id()))
        .role("button")
        .label(name.clone())
        .gap(4.0)
        .items_center()
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| avatar::open(s, &opened, previous, tx))
        .children(own.then(|| rune::icon(&icons::LOCK, 12.0).color(k.c.icon_faint)))
        .child(text(name).font(k.ty.ui).color(k.c.text_base).truncate().max_w(160.0));
    col()
        .gap(4.0)
        .w(180.0)
        .child(caption(k, title))
        .child(face)
        .child(link)
        .children((!tags.is_empty()).then(|| caption(k, tags)))
}

fn avatars(s: &State, k: &Kit, item: &Row) -> El {
    let had_one = !item.previous_image_url.is_empty() || !item.previous_thumbnail_url.is_empty();
    row()
        .gap(12.0)
        .items_start()
        .flex_wrap()
        .children(had_one.then(|| avatar_card(s, k, item, true)))
        .children(had_one.then(|| rune::icon(&icons::ARROW_RIGHT, 14.0).color(k.c.icon_faint)))
        .child(avatar_card(s, k, item, false))
}

fn bio(k: &Kit, item: &Row) -> El {
    let old = replace_bio_symbols(&item.previous_bio);
    let new = replace_bio_symbols(&item.bio);
    let (shown, ranges) = diff::difference(&old, &new);
    let spans = ranges
        .into_iter()
        .filter(|(mark, _)| *mark != Mark::Same)
        .map(|(mark, range)| {
            let color = if mark == Mark::Added { k.c.text_accent } else { k.c.danger.icon };
            Span::new(range.start, range.end).bold().color(color)
        })
        .collect();
    rich(shown, spans).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere().w_full()
}

pub fn preview_overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some((title, url)) = &s.features.feed.preview else { return };
    Dialog::new("feed-preview", title.clone())
        .open(true)
        .width(520.0)
        .fit()
        .child(crate::ui::dialog_body("feed-preview-body", picture(s, k, url, 488.0, 366.0)))
        .on_close(|s: &mut State| s.features.feed.preview = None)
        .build(k, layer);
}
