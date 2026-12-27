//! Graph settings: the layout sliders and the people left out.

use std::borrow::Cow;
use std::sync::Arc;

use rune::{col, row, spacer, text, El, Tx};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit, Slider, TextInput};

use super::view::key;
use super::{load, model, person};
use crate::mutual::{Layout, LAYOUT_LIMITS};
use crate::state::State;
use crate::ui::icons;

/// Each slider's text key, step and decimals, in the order of the limits.
const SLIDERS: [(&str, f32, usize); 4] = [
    ("layout_iterations", 100.0, 0),
    ("layout_spacing", 1.0, 0),
    ("edge_curvature", 0.01, 2),
    ("community_separation", 0.1, 1),
];

/// Changing these two moves people, so the layout runs again.
fn apply(s: &mut State, name: &'static str) {
    load::save_setting(s, name);
    match name {
        "layoutIterations" | "layoutSpacing" => load::lay_out(s),
        "communitySeparation" => load::reposition(s),
        _ => s.features.mutual.revision += 1,
    }
    person::relayout(s);
}

pub(super) fn slider(s: &State, k: &Kit, at: usize, width: f32) -> El {
    let (name, min, max) = LAYOUT_LIMITS[at];
    let (words, step, decimals) = SLIDERS[at];
    let value = s.features.mutual.settings.get(name).unwrap_or(min);
    let label = key(&format!("settings.{words}"));
    col()
        .w_full()
        .gap(3.0)
        .child(
            row()
                .w_full()
                .child(text(label.clone()).font(k.ty.ui).color(k.c.text_base))
                .child(spacer())
                .child(text(format!("{value:.decimals$}")).font(k.ty.ui).color(k.c.text_muted)),
        )
        .child(
            Slider::new(format!("mutual-{words}"), value as f32)
                .range(min as f32..=max as f32)
                .step(step)
                .label(label)
                .hide_label()
                .width(width)
                .on_change(move |s: &mut State, value, done| {
                    s.features.mutual.settings.set(name, f64::from(value));
                    if done {
                        apply(s, name);
                    }
                })
                .build(&crate::ui::bright_knobs(k)),
        )
        .child(
            text(key(&format!("settings.{words}_help")))
                .font(crate::ui::small_print(k))
                .color(k.c.text_muted)
                .wrap()
                .w_full(),
        )
}

pub(super) fn toggle_excluded(s: &mut State, id: &str) {
    let slice = &mut s.features.mutual;
    match slice.excluded.iter().position(|other| other == id) {
        Some(at) => {
            slice.excluded.remove(at);
        }
        None => slice.excluded.push(id.to_owned()),
    }
    load::save_excluded(s);
    load::lay_out(s);
}

/// Everyone in the snapshot who can be hidden, by name, narrowed by the search.
pub(super) fn options(s: &State, query: &str) -> Vec<(String, String)> {
    let Some(snapshot) = s.features.mutual.snapshot.as_ref() else { return Vec::new() };
    let me = s.store.me();
    let graph = model::build(
        snapshot,
        |id| {
            let friend = s.store.roster.friends.get(id).map(|f| f.name.clone());
            let drawn = || {
                let scene = &s.features.mutual.scene;
                scene.index.get(id).map(|i| scene.graph.nodes[*i].label.clone())
            };
            friend.filter(|n| !n.is_empty()).or_else(drawn)
        },
        &[],
    );
    let query = query.trim().to_lowercase();
    let mut out: Vec<(String, String)> = graph
        .nodes
        .into_iter()
        .filter(|node| node.id != me)
        .map(|node| (node.id, node.label))
        .filter(|(id, label)| {
            query.is_empty()
                || label.to_lowercase().contains(&query)
                || id.to_lowercase().contains(&query)
        })
        .collect();
    out.sort_by_cached_key(|(_, label)| label.to_lowercase());
    out
}

fn excluded_list(s: &State, k: &Kit) -> El {
    let found = Arc::new(options(s, &s.features.mutual.exclude_search.text));
    if found.is_empty() {
        return text(crate::i18n::display("view.charts.empty.no_friends_match_this_search"))
            .font(k.ty.small)
            .color(k.c.text_muted)
            .h(180.0);
    }
    let keys = Arc::clone(&found);
    let count = found.len();
    col()
        .key("mutual-exclude-scroll")
        .w_full()
        .h(180.0)
        .scroll(rune::ScrollSpec::default())
        .child(
            col()
                .key("mutual-exclude-rows")
                .w_full()
                .growth(rune::GrowthSpec::default())
                .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                    count,
                    28.0,
                    move |_: &State, i| Cow::Owned(keys[i].0.clone()),
                    move |s: &State, i| {
                        let k = crate::ui::kit(s);
                        let (id, label) = found[i].clone();
                        let on = s.features.mutual.excluded.contains(&id);
                        Checkbox::new(on)
                            .label(label)
                            .on_toggle(move |s: &mut State| toggle_excluded(s, &id))
                            .build(&k)
                            .key(format!("mutual-exclude-{i}"))
                            .h(28.0)
                    },
                ),
        )
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let slice = &s.features.mutual;
    let stat = |name: &str, value: usize| {
        col()
            .grow(1.0)
            .child(text(value.to_string()).font(k.ty.body_medium).color(k.c.text_base))
            .child(text(key(name)).font(k.ty.small).color(k.c.text_muted))
    };
    let body = col()
        .key("mutual-settings-body")
        .w_full()
        .shrink()
        .min_h(0.0)
        .px(16.0)
        .pt(2.0)
        .pb(16.0)
        .gap(14.0)
        .scroll(rune::ScrollSpec::default())
        .child(
            row()
                .w_full()
                .child(stat("settings.stat_nodes", slice.scene.graph.nodes.len()))
                .child(stat("settings.stat_links", slice.scene.graph.links.len()))
                .child(stat("settings.stat_hidden", slice.excluded.len())),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(key("settings.layout_section")).font(k.ty.small_medium).color(k.c.text_muted))
                .child(spacer())
                .child(
                    Button::new(key("settings.reset_defaults"))
                        .variant(ButtonVariant::Neutral)
                        .disabled(slice.settings == Layout::default())
                        .on_press(reset)
                        .build(k)
                        .key("mutual-reset"),
                ),
        )
        .children((0..SLIDERS.len()).map(|at| slider(s, k, at, 440.0)))
        .child(text(key("settings.exclude_friends")).font(k.ty.small_medium).color(k.c.text_muted))
        .child(text(key("settings.exclude_friends_help")).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full())
        .child(
            TextInput::new(&slice.exclude_search)
                .label(key("settings.exclude_friends_placeholder"))
                .placeholder(key("settings.exclude_friends_placeholder"))
                .leading_icon(&icons::SEARCH)
                .width(None)
                .on_edit(|s: &mut State| &mut s.features.mutual.exclude_search)
                .on_change(|_: &mut State, _: &mut Tx| {})
                .build(k)
                .key("mutual-exclude-search"),
        )
        .child(excluded_list(s, k));
    Dialog::new("mutual-settings-dialog", key("settings.title"))
        .open(true)
        .width(480.0)
        .fit()
        .child(body)
        .on_close(|s: &mut State| s.features.mutual.settings_open = false)
        .build(k, layer);
}

pub(super) fn reset(s: &mut State) {
    s.features.mutual.settings = Layout::default();
    for (name, _, _) in LAYOUT_LIMITS {
        load::save_setting(s, name);
    }
    load::lay_out(s);
    person::relayout(s);
}
