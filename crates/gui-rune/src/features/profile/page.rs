//! The profile as one scrolling column: head, tabs, the open tab.

use rune::{El, ScrollSpec, col};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::{head, tabs};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

/// `id` is who `s.dialog` holds; the slice may still be catching up.
pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>, id: &str, wide: bool) -> El {
    let p = &s.features.profile;
    let padding = if wide { 20.0 } else { 12.0 };
    let mut page = col()
        .key(format!("profile-{id}"))
        .w_full()
        .h_full()
        .gap(12.0)
        .padding(padding)
        .scroll(ScrollSpec::default());
    // Where the profile's own name will be, not against the edge.
    let waiting = || rune::row().w_full().justify_center().pt(48.0).child(Spinner::new().build(k));
    if p.id != id {
        return page.child(waiting());
    }
    let unknown = p.user.get("id").is_none() && p.user.get("displayName").is_none();
    if unknown {
        match &p.load {
            Load::Failed(error) => {
                return page
                    .child(tabs::note(k, &i18n::display("dialog.user.error.user_profile_unavailable")))
                    .child(tabs::note(k, error))
                    .child(
                        Button::new(i18n::display("common.action.retry"))
                            .variant(ButtonVariant::Neutral)
                            .control_size(ControlSize::Small)
                            .on_press_tx(super::load::refresh)
                            .build(k)
                            .key("profile-retry"),
                    );
            }
            Load::Idle | Load::Loading => return page.child(waiting()),
            Load::Ready => {}
        }
    } else if let Load::Failed(error) = &p.load {
        page = page.child(tabs::note(k, error));
    }
    let head = head::build(s, k, layer);
    page.child(super::backdrop::behind(s, k, head))
        .child(super::strip::build(s, k, layer, wide))
        .child(crate::ui::motion::rise(
            col().key(format!("profile-tab-{}", super::lists::current(s).key())).w_full().child(tabs::body(s, k, layer, wide)),
        ))
}
