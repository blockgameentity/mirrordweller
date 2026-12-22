//! The profile background a person picked, drawn behind their head block.

use rune::{Color, El, SurfaceFit, col, el};
use rune_kit::Kit;

use super::model::text as field;
use crate::state::State;

/// How much of the card shows over the picture, so text stays readable.
const SCRIM: f32 = 0.55;

fn hex(value: &str) -> Option<Color> {
    let digits = value.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(crate::ui::kit::rgb)
}

/// `head` as it was when they have no background or the preference is off.
pub(super) fn behind(s: &State, k: &Kit, head: El) -> El {
    let p = &s.features.profile;
    if !p.prefs.background {
        return head;
    }
    match field(&p.user, "backgroundType") {
        "gradient" => {
            let top = hex(field(&p.user, "backgroundGradientTop"));
            let bottom = hex(field(&p.user, "backgroundGradientBottom"));
            match (top, bottom) {
                (Some(top), Some(bottom)) => col()
                    .w_full()
                    .padding(8.0)
                    .radius(12.0)
                    .gradient(top.alpha(1.0 - SCRIM), bottom.alpha(1.0 - SCRIM))
                    .child(head),
                _ => head,
            }
        }
        "texture" => {
            let url = crate::profilebackgrounds::background_url(field(&p.user, "backgroundTextureId"));
            let Some(pixels) =
                url.and_then(|url| s.ui.images.get(&s.backend, &url, 512.0))
            else {
                return head;
            };
            let cover = |child: El| child.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
            col()
                .w_full()
                .padding(8.0)
                .clip_rounded(12.0)
                .child(cover(el().pixels_fit(&pixels, SurfaceFit::Fill)))
                .child(cover(el().fill(k.c.bg_base.alpha(SCRIM))))
                .child(head)
        }
        _ => head,
    }
}
