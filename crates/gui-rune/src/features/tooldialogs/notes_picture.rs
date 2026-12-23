//! A friend's picture, large, over the note export.

use rune::{El, SurfaceFit, col, el, text};
use rune_kit::{Dialog, Kit};

use crate::state::State;
use crate::vrchatendpoint::convert_file_url_to_image_url;

const SIDE: f32 = 420.0;

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.notes;
    let Some(item) = data.picture.as_ref().and_then(|id| data.rows.iter().find(|r| &r.id == id))
    else {
        return;
    };
    let url = convert_file_url_to_image_url(Some(&item.icon), "512", None);
    let picture = match s.ui.images.get(&s.backend, &url, SIDE) {
        Some(pixels) => el().size(SIDE, SIDE).radius(8.0).pixels_fit(&pixels, SurfaceFit::Fit),
        None => el().size(SIDE, SIDE).radius(8.0).fill(k.c.surface_raised).center().child(
            text(item.name.chars().next().unwrap_or('?').to_uppercase().to_string())
                .font(k.ty.body_medium)
                .color(k.c.text_muted),
        ),
    };
    Dialog::new("note-picture", item.name.clone())
        .open(true)
        .width(SIDE + 32.0)
        .fit()
        .child(col().w_full().items_center().px(16.0).pb(16.0).child(picture))
        .on_close(|s: &mut State| s.features.tooldialogs.notes.picture = None)
        .build(k, layer);
}
