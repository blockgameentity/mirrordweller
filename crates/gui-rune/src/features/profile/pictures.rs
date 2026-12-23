//! Where the head gets its pictures: ones the profile already holds, which is
//! how the offline demo has any, else the shared downloads.

use rune::Pixels;

use crate::state::State;

pub(super) fn get(s: &State, url: &str, points: f32) -> Option<Pixels> {
    match s.features.profile.local.get(url) {
        Some(image) => Some(image.pixels().clone()),
        None => s.ui.images.get(&s.backend, url, points),
    }
}
