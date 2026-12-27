//! What the colours and sizes mean, how much was fetched, and the filters.

use rune::{col, el, row, spacer, text, El, Tx};
use rune_kit::{Checkbox, Kit, Slider};

use super::canvas::shorten;
use super::communities::circle_color;
use super::view::key;
use super::{load, model};
use crate::i18n;
use crate::mutual::{count_isolated, count_unavailable, MIN_DEGREE_LIMITS};
use crate::state::State;

fn note(k: &Kit, words: String) -> El {
    text(words).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
}

fn line(k: &Kit, label: String, value: String) -> El {
    row()
        .w_full()
        .gap(8.0)
        .child(text(label).font(k.ty.small).color(k.c.text_muted))
        .child(spacer())
        .child(text(value).font(k.ty.small).color(k.c.text_base))
}

/// What the graph's colours and sizes mean, and its filters. `wide` has room for the
/// three parts beside each other.
pub(super) fn build(s: &State, k: &Kit, wide: bool) -> El {
    let parts = [circles(s, k), meaning(s, k), filters(s, k)];
    let legend = if wide {
        row().gap(32.0).items_start().children(parts.map(|part| part.grow(1.0).w(0.0)))
    } else {
        col().gap(8.0).children(parts)
    };
    legend.key("mutual-legend").w_full()
}

fn circles(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let scene = &slice.scene;
    let focused = slice.filters.focused_community;
    let panel = col().w_full().gap(8.0).child(
        text(key("legend.circles")).font(k.ty.small_medium).color(k.c.text_muted),
    );
    let mut circles = col().w_full().gap(1.0);
    for (index, circle) in scene.communities.iter().enumerate().filter(|(_, c)| c.named) {
        let on = focused == Some(index);
        let faded = focused.is_some() && !on;
        let mut entry = row()
            .key(format!("mutual-circle-{index}"))
            .role("button")
            .label(format!("{} {}", circle.label, circle.size))
            .checked(on)
            .w_full()
            .h(26.0)
            .px(6.0)
            .gap(8.0)
            .radius(6.0)
            .items_center()
            .hover_fill(k.c.hover)
            .on_press_tx(move |s: &mut State, tx: &mut Tx| focus(s, index, tx))
            .child(el().size(10.0, 10.0).radius(5.0).fill(circle_color(index, true, s.dark)))
            .child(
                text(shorten(&circle.label))
                    .font(if on { k.ty.small_medium } else { k.ty.small })
                    .color(if faded { k.c.text_muted } else { k.c.text_base })
                    .grow(1.0),
            )
            .child(text(circle.size.to_string()).font(k.ty.small).color(k.c.text_muted));
        if on {
            entry = entry.fill(k.c.surface_raised);
        }
        circles = circles.child(entry);
    }
    let panel = panel.child(circles);
    let others = scene.communities.iter().filter(|c| !c.named && c.size > 1).count();
    panel.children((others > 0).then(|| {
        note(
            k,
            i18n::display_with(
                "view.charts.mutual_friend.legend.more_circles",
                &[("count", &others.to_string())],
            ),
        )
    }))
}

fn meaning(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let scene = &slice.scene;
    let mut panel = col().w_full().gap(8.0).child(note(k, key("legend.size_means_degree")));
    let unknown = count_unavailable(&scene.graph);
    if unknown > 0 {
        panel = panel.child(note(k, key("legend.hollow_means_unknown")));
    }
    panel = panel.child(note(k, key("legend.cross_edges")));
    panel.child(
        Checkbox::new(slice.cross_only)
            .label(key("legend.cross_edges_only"))
            .on_toggle(|s: &mut State| s.features.mutual.cross_only = !s.features.mutual.cross_only)
            .build(k)
            .key("mutual-cross"),
    )
}

fn filters(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let scene = &slice.scene;
    let min = slice.filters.min_degree;
    let isolated = count_isolated(&scene.graph);
    let help = [
        ("legend.isolated_nodes", isolated.no_connections),
        ("legend.unavailable_nodes", isolated.unavailable),
    ]
    .map(|(name, count)| {
        i18n::display_with(
            &format!("view.charts.mutual_friend.{name}"),
            &[("count", &count.to_string())],
        )
    })
    .join(" · ");
    col()
        .w_full()
        .gap(8.0)
        .child(coverage(s, k))
        .child(line(k, key("legend.min_degree"), min.to_string()))
        .child(
            Slider::new("mutual-min-degree", min as f32)
                .range(MIN_DEGREE_LIMITS.0 as f32..=MIN_DEGREE_LIMITS.1 as f32)
                .step(1.0)
                .label(key("legend.min_degree"))
                .hide_label()
                .width(220.0)
                .on_change_tx(|s: &mut State, value, done, tx: &mut Tx| {
                    s.features.mutual.filters.min_degree = value.round() as i64;
                    if done {
                        load::refilter(s);
                        load::frame_shown(s, tx);
                    }
                })
                .build(&crate::ui::bright_knobs(k)),
        )
        .child(note(k, help))
}

fn focus(s: &mut State, index: usize, tx: &mut Tx) {
    let filters = &mut s.features.mutual.filters;
    filters.focused_community = (filters.focused_community != Some(index)).then_some(index);
    load::refilter(s);
    load::frame_shown(s, tx);
}

pub(super) fn coverage_of(s: &State) -> model::Coverage {
    s.features.mutual.snapshot.as_ref().map_or_else(Default::default, |snapshot| {
        model::coverage(snapshot, s.store.roster.friends.keys().map(String::as_str))
    })
}

fn coverage(s: &State, k: &Kit) -> El {
    let covered = coverage_of(s);
    let value = i18n::display_with(
        "view.charts.mutual_friend.legend.coverage_value",
        &[("fetched", &covered.fetched.to_string()), ("total", &covered.friends.to_string())],
    );
    let mut block = col().w_full().gap(2.0).child(line(k, key("legend.coverage"), value));
    if covered.unavailable > 0 {
        block = block.child(line(k, key("legend.coverage_unavailable"), covered.unavailable.to_string()));
    }
    if let Some(at) = covered.last_fetched_ms {
        block = block.child(line(k, key("legend.coverage_updated"), date(at)));
    }
    block
}

pub(super) fn date(millis: i64) -> String {
    crate::i18n::moment::local(millis).map_or_else(String::new, |at| crate::i18n::moment::recent(&at))
}
