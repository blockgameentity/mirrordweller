//! The selected person, and confirming a refresh of someone not on the list.

use rune::{col, el, icon, row, spacer, text, El, SurfaceFit, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, Kit};

use super::canvas::select;
use super::communities::circle_color;
use super::view::key;
use super::{fetch, legend, load};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub(super) fn build(s: &State, k: &Kit) -> Option<El> {
    let slice = &s.features.mutual;
    let id = slice.selected.as_ref()?;
    let &index = slice.scene.index.get(id)?;
    let node = &slice.scene.graph.nodes[index];
    let community = slice.scene.community_of[index];
    let circle = &slice.scene.communities[community];

    let url = match s.store.roster.friends.get(id) {
        Some(friend) if !friend.icon_url.is_empty() => friend.icon_url.as_str(),
        _ => slice.pictures.get(id).map_or("", String::as_str),
    };
    let face = el().size(44.0, 44.0).radius(22.0).clip_rounded(22.0);
    let face = match s.ui.images.get(&s.backend, url, 44.0) {
        Some(pixels) => face.child(el().size(44.0, 44.0).pixels_fit(&pixels, SurfaceFit::Fill)),
        None => face.fill(k.c.surface_raised).center().child(icon(&icons::USER, 18.0).color(k.c.icon_faint)),
    };

    let status = status(node);
    let chip = row()
        .key("mutual-card-circle")
        .role("button")
        .label(circle.label.clone())
        .h(24.0)
        .px(8.0)
        .gap(6.0)
        .radius(12.0)
        .items_center()
        .border(1.0, k.c.border_muted)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            s.features.mutual.filters.focused_community = Some(community);
            load::refilter(s);
            load::frame_shown(s, tx);
        })
        .child(el().size(8.0, 8.0).radius(4.0).fill(circle_color(community, circle.named, s.dark)))
        .child(text(super::canvas::shorten(&circle.label)).font(k.ty.small).color(k.c.text_base));

    let (open, open_name) = (id.clone(), node.label.clone());
    let refresh = id.clone();
    let hide = id.clone();
    let busy = slice.refreshing.is_some() || slice.progress.running();
    Some(
        col()
            .key("mutual-card")
            .w_full()
            .gap(8.0)
            .padding(12.0)
            .radius(10.0)
            .border(1.0, k.c.border_muted)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(face)
                    .child(spacer())
                    .child(
                        IconButton::new(&icons::X)
                            .variant(rune_kit::IconButtonVariant::GhostMuted)
                            .label(i18n::display("common.actions.close"))
                            .on_press(|s: &mut State| select(s, None))
                            .build(k)
                            .key("mutual-card-close"),
                    ),
            )
            .child(text(node.label.clone()).font(k.ty.body_medium).color(k.c.text_base).wrap().w_full())
            .child(
                text(format!("{} {}", node.degree, i18n::display("view.charts.label.connections")))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            )
            .child(row().child(chip))
            .child(text(status).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full())
            .child(
                Button::new(i18n::display("common.actions.view_profile"))
                    .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                        crate::shell::inspect(s, Kind::User, &open, &open_name, tx);
                    })
                    .build(k)
                    .key("mutual-card-profile"),
            )
            .child(
                Button::new(i18n::display("common.actions.refresh"))
                    .variant(ButtonVariant::Neutral)
                    .icon(&icons::REFRESH_CW)
                    .disabled(busy)
                    .on_press(move |s: &mut State| {
                        if s.store.roster.friends.contains_key(&refresh) {
                            fetch::refresh_one(s, refresh.clone());
                        } else {
                            s.features.mutual.confirm = Some(refresh.clone());
                        }
                    })
                    .build(k)
                    .key("mutual-card-refresh"),
            )
            .child(
                Button::new(key("actions.hide_from_graph"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(move |s: &mut State| super::settings::toggle_excluded(s, &hide))
                    .build(k)
                    .key("mutual-card-hide"),
            ),
    )
}

pub(super) fn confirm(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(id) = s.features.mutual.confirm.clone() else { return };
    let words = i18n::display(
        "view.charts.modal.this_node_is_not_currently_in_the_friend_roster_continue_refreshing_its_mutual_friends_cache",
    );
    let body = col()
        .w_full()
        .gap(14.0)
        .px(16.0)
        .pb(16.0)
        .child(text(words).font(k.ty.ui).color(k.c.text_base).wrap().w_full())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(spacer())
                .child(
                    Button::new(i18n::display("common.actions.cancel"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut State| s.features.mutual.confirm = None)
                        .build(k)
                        .key("mutual-confirm-cancel"),
                )
                .child(
                    Button::new(i18n::display("common.actions.refresh"))
                        .on_press(move |s: &mut State| {
                            s.features.mutual.confirm = None;
                            fetch::refresh_one(s, id.clone());
                        })
                        .build(k)
                        .key("mutual-confirm-ok"),
                ),
        );
    Dialog::new("mutual-confirm", i18n::display("view.charts.modal.refresh_non_friend_mutuals"))
        .open(true)
        .width(420.0)
        .fit()
        .child(body)
        .on_close(|s: &mut State| s.features.mutual.confirm = None)
        .build(k, layer);
}

/// Whether their list is shared, and when it was last asked for.
pub(super) fn status(node: &crate::mutual::Node) -> String {
    if node.opted_out {
        key("label.mutuals_unavailable")
    } else if let Some(at) = node.last_fetched_at {
        i18n::labelled(key("context_menu.last_fetched"), legend::date(at))
    } else {
        key("label.never_fetched")
    }
}
