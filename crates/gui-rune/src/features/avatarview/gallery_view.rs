//! The gallery tab: one image at a time.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Spinner};

use super::gallery;
use super::model::Avatar;
use super::widgets::{note, small};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

pub fn view(s: &State, k: &Kit, avatar: &Avatar) -> El {
    let shown = &s.features.avatarview.gallery;
    let manage = !avatar.row.author_id.is_empty() && avatar.row.author_id == s.store.me();
    let mut body = col().key("avatar-gallery").w_full().gap(8.0);
    if manage {
        let upload = Button::new(i18n::display("dialog.screenshot_metadata.upload"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .disabled(shown.busy)
            .on_press_tx(gallery::upload)
            .build(k)
            .key("gallery-upload");
        let mut line = row().w_full().gap(8.0).items_center().child(upload);
        if shown.busy {
            line = line.child(Spinner::new().build(k));
        }
        body = body.child(line);
    }
    if let Some(wait) = crate::ui::loading(k, &shown.load, |s: &mut State, _| gallery::load(s)) {
        if shown.images.is_empty() || matches!(shown.load, Load::Failed(_)) {
            return body.child(wait);
        }
    }
    let Some(image) = shown.images.get(shown.at) else {
        return body.child(note(k, &i18n::display("dialog.avatar.empty.no_gallery_images")));
    };
    let frame = el()
        .key("gallery-image")
        .w_full()
        .h(180.0)
        .clip_rounded(8.0)
        .fill(k.c.surface_raised);
    let url = image.url.clone();
    let picture = match s.ui.images.get(&s.backend, &image.url, 512.0) {
        Some(pixels) => frame
            .role("button")
            .label(avatar.row.name.clone())
            .on_press(move |s: &mut State| s.features.avatarview.preview = Some(url.clone()))
            .child(el().w_full().h(180.0).pixels_fit(&pixels, SurfaceFit::Fit)),
        None => frame,
    };
    let count = shown.images.len();
    let arrow = |key: &str, icon, label: &str, on: bool, by: isize| {
        IconButton::new(icon)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.to_owned())
            .help(label.to_owned())
            .disabled(!on)
            .on_press(move |s: &mut State| {
                let gallery = &mut s.features.avatarview.gallery;
                gallery.at = gallery.at.saturating_add_signed(by);
            })
            .build(k)
            .key(key.to_owned())
    };
    let previous = i18n::display("message.image.previous");
    let next = i18n::display("message.image.next");
    let pager = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .justify_center()
        .child(arrow("gallery-previous", &icons::CHEVRON_LEFT, &previous, shown.at > 0, -1))
        .child(
            text(format!("{} / {count}", shown.at + 1))
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(arrow("gallery-next", &icons::CHEVRON_RIGHT, &next, shown.at + 1 < count, 1));
    body = body.child(picture).child(pager);
    if manage {
        let mut line = row().w_full().flex_wrap().gap(4.0);
        if shown.at > 0 && !shown.busy {
            line = line.child(small(
                k,
                "gallery-earlier",
                i18n::display("dialog.avatar.info.gallery_move_earlier"),
                |s, _| gallery::shift(s, false),
            ));
        }
        if shown.at + 1 < count && !shown.busy {
            line = line.child(small(
                k,
                "gallery-later",
                i18n::display("dialog.avatar.info.gallery_move_later"),
                |s, _| gallery::shift(s, true),
            ));
        }
        if !shown.busy {
            let id = image.file_id.clone();
            line = line.child(small(
                k,
                "gallery-delete",
                i18n::display("dialog.avatar.info.gallery_delete_image"),
                move |s, _| gallery::ask_delete(s, &id),
            ));
        }
        body = body.child(line);
    }
    body
}
