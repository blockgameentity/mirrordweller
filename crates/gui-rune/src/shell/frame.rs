//! What stands where in the window once someone is signed in.

use rune::{Cx, El, col, el, row};
use rune_kit::Kit;

use super::{detail_is_wide, dock, full_page, is_phone, nav, page, panel, status, topbar};
use crate::state::State;

/// Keeps everything clear of a phone's status and navigation bars, camera cutout and on-screen
/// keyboard, which the window reaches under. Desktop windows have none of them.
pub(super) fn clear_of_bars(page: El, k: &Kit, zoom: f32, cx: &Cx<State>) -> El {
    // Reported in unzoomed points.
    let [top, right, bottom, left] = cx.safe_area().map(|inset| inset / zoom);
    let bottom = bottom.max(cx.keyboard_inset() / zoom);
    if [top, right, bottom, left] == [0.0; 4] {
        return page;
    }
    col()
        .key("clear-of-bars")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .child(el().w_full().grow(1.0).min_h(0.0).child(page))
}

/// How much of a phone's window its bars take at the bottom.
pub(crate) fn phone_bars(s: &State) -> f32 {
    if !s.signed_in {
        return 0.0;
    }
    nav::BOTTOM_BAR + if status::matters(s) { status::BRIEF } else { 0.0 }
}

/// What `under` draws, or the open detail over it where that takes its place.
fn stage(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    under: impl FnOnce(&State, &Kit, &mut Vec<El>) -> El,
) -> El {
    let covered = full_page(s);
    // Its menus belong to what cannot be reached.
    let mut unseen = Vec::new();
    let page = under(s, k, if covered { &mut unseen } else { &mut *layer });
    let detail = covered.then(|| dock::detail(s, k, layer, detail_is_wide(s)));
    crate::ui::stacked("stage", page, detail)
}

pub(super) fn signed_in(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let frame = col().w_full().h_full().child(topbar::build(s, k));
    if s.window_sidebar_mode {
        return frame
            .child(dock::full(s, k, layer).w_full().grow(1.0).min_h(0.0))
            .child(status::build(s, k, layer));
    }
    let full = full_page(s);
    if is_phone(s) {
        let main = if panel::phone_list(s) {
            dock::full(s, k, layer)
        } else {
            stage(s, k, layer, |s, k, layer| page::main_pane(s, k, layer, s.route))
        };
        return frame
            .child(main.w_full().grow(1.0).min_h(0.0))
            .children(status::matters(s).then(|| status::brief(s, k, layer)))
            .child(nav::bottom_bar(s, k, layer));
    }
    let main = stage(s, k, layer, |s, k, layer| page::main_pane(s, k, layer, s.route));
    frame
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_stretch()
                .child(nav::build(s, k))
                .child(main.grow(1.0).w(0.0))
                .children((panel::visible(s) && !full).then(|| dock::build(s, k, layer))),
        )
        .child(status::build(s, k, layer))
}
