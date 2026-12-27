//! The graph itself: links as one drawing, people as dots that can be pressed.

use std::hash::{DefaultHasher, Hash, Hasher};

use rune::{el, text, El, Shape, TextStyle, Tx};
use rune_kit::{Canvas, Kit, ZoomPan};

use super::communities::circle_color;
use super::{load, Slice};
use crate::entitydialog::Kind;
use crate::state::State;
use crate::ui::kit::rgb;

/// The smallest a node showing a picture is drawn.
const IMAGE_RADIUS: f32 = 12.0;

pub(super) fn shorten(label: &str) -> String {
    if label.chars().count() <= 20 {
        label.to_owned()
    } else {
        label.chars().take(19).chain(std::iter::once('…')).collect()
    }
}

pub(super) fn build(s: &State, k: &Kit) -> El {
    let slice = &s.features.mutual;
    let [width, height] = slice.size;
    let pane = if slice.pane[0] > 1.0 { slice.pane } else { [800.0, 560.0] };
    // Text and hairlines only need redoing when the zoom moves a step.
    let now = on_screen_scale(&slice.zoom.0, [width, height], pane, 12.0);
    let step = (now.ln() / 0.2).round();
    let mut hasher = DefaultHasher::new();
    (slice.revision, &slice.selected, &slice.hovered, slice.cross_only).hash(&mut hasher);
    (step as i32, s.dark, slice.settings.edge_curvature.to_bits()).hash(&mut hasher);
    // A picture that has finished loading must show.
    for i in focused_group(s) {
        picture(s, &slice.scene.graph.nodes[i].id, 32.0).is_some().hash(&mut hasher);
    }
    let body = rune::memo("mutual-graph-drawing", hasher.finish(), || {
        drawing(s, k, (step * 0.2).exp())
    });
    Canvas::new(|s: &mut State| &mut s.features.mutual.zoom.0, [width, height], body)
        .key("mutual-graph")
        .label(crate::i18n::t("ui.mutual.graph", "Mutual friends graph"))
        .padding(12.0)
        .min_scale(0.08)
        .max_scale(5.0)
        .grows(true)
        .build(&slice.zoom.0, pane)
}

/// Screen points per unit of the graph. A fitted view is worked out from the
/// pane, as the canvas only knows it once laid out and names would start tiny.
pub(super) fn on_screen_scale(zoom: &ZoomPan, content: [f32; 2], pane: [f32; 2], pad: f32) -> f32 {
    let fit = |axis: usize| (pane[axis] - 2.0 * pad) / content[axis].max(1.0);
    let scale = if zoom.fitted() { fit(0).min(fit(1)) } else { zoom.scale() };
    scale.clamp(0.08, 5.0)
}

/// The hovered or selected person and everyone linked to them.
fn focused_group(s: &State) -> Vec<usize> {
    let slice = &s.features.mutual;
    let focus = slice.hovered.as_ref().or(slice.selected.as_ref());
    let Some(&i) = focus.and_then(|id| slice.scene.index.get(id)) else {
        return Vec::new();
    };
    if slice.shown.get(i) != Some(&true) {
        return Vec::new();
    }
    std::iter::once(i).chain(slice.scene.neighbors[i].iter().copied()).collect()
}

fn drawing(s: &State, k: &Kit, scale: f32) -> El {
    let slice = &s.features.mutual;
    let scene = &slice.scene;
    let at = &slice.at;
    let shown = &slice.shown;
    // Only the pointer dims the rest; a selection is marked and keeps its links lit.
    let focus = slice
        .hovered
        .as_ref()
        .and_then(|id| scene.index.get(id))
        .copied()
        .filter(|i| shown.get(*i).copied().unwrap_or(false));
    let selected = slice.selected.as_ref().and_then(|id| scene.index.get(id)).copied();
    let mut near = vec![false; scene.graph.nodes.len()];
    if let Some(i) = focus {
        near[i] = true;
        for &n in &scene.neighbors[i] {
            near[n] = true;
        }
    }
    let mut root = el()
        .size(slice.size[0], slice.size[1])
        .child(rune::canvas(links(s, k, scale, focus, selected)).absolute(0.0, 0.0).size(slice.size[0], slice.size[1]));
    for (i, node) in scene.graph.nodes.iter().enumerate() {
        if !shown.get(i).copied().unwrap_or(false) {
            continue;
        }
        let dim = focus.is_some() && !near[i];
        let circle = &scene.communities[scene.community_of[i]];
        let mut color = circle_color(scene.community_of[i], circle.named, s.dark);
        if dim {
            color = color.mix(k.c.bg_base, 0.72);
        }
        let unavailable = crate::mutual::is_unavailable(node);
        let grown = match () {
            () if focus == Some(i) => 1.55,
            () if selected == Some(i) => 1.35,
            () => 1.0,
        };
        let mut radius = scene.radius[i] * grown;
        // A picture needs room to be seen.
        let face = if near[i] && !unavailable {
            picture(s, &node.id, radius.max(IMAGE_RADIUS) * 2.0)
        } else {
            None
        };
        if face.is_some() {
            radius = radius.max(IMAGE_RADIUS);
        }
        let [x, y] = at[i];
        let size = radius * 2.0;
        let unavailable = crate::mutual::is_unavailable(node);
        let (id, hover) = (node.id.clone(), node.id.clone());
        let (open, name) = (node.id.clone(), node.label.clone());
        let mut dot = el()
            .key(format!("node-{}", node.id))
            .absolute(x - radius, y - radius)
            .size(size, size)
            .radius(radius)
            .center()
            .role("button")
            .label(node.label.clone())
            .help(format!(
                "{} · {} {} · {} · {}",
                node.label,
                node.degree,
                crate::i18n::display("view.charts.label.connections"),
                circle.label,
                super::card::status(node)
            ))
            .on_press(move |s: &mut State| select(s, Some(id.clone())))
            .on_double_press_tx(move |s: &mut State, tx: &mut Tx| {
                crate::shell::inspect(s, Kind::User, &open, &name, tx);
            })
            .on_hover_change(move |s: &mut State, on, _: &mut Tx| {
                let slice = &mut s.features.mutual;
                if on {
                    slice.hovered = Some(hover.clone());
                    load::pictures(s);
                } else if slice.hovered.as_ref() == Some(&hover) {
                    slice.hovered = None;
                }
            });
        // A ring marks people whose list is unknown, colour or not.
        dot = if unavailable {
            dot.fill(k.c.bg_base).border((radius * 0.3).max(1.2), color)
        } else {
            dot.fill(color)
        };
        if let Some(pixels) = face {
            dot = dot.clip_rounded(radius).border((radius * 0.18).max(1.0), color).child(
                el().size(size, size).radius(radius).pixels_fit(&pixels, rune::SurfaceFit::Fill),
            );
        }
        if selected == Some(i) {
            root = root.child(
                el().absolute(x - radius - 3.0, y - radius - 3.0)
                    .size(size + 6.0, size + 6.0)
                    .radius(radius + 3.0)
                    .border(1.5 / scale.min(1.0), k.c.text_base),
            );
        }
        root = root.child(dot);
    }
    for i in labelled(slice, scale, focus, &near) {
        let [x, y] = at[i];
        let size = 11.0 / scale;
        root = root.child(
            el().absolute(x - 70.0 / scale, y + scene.radius[i] + 1.0)
                .size(140.0 / scale, size * 1.4)
                .center()
                .child(
                    text(shorten(&scene.graph.nodes[i].label))
                        .font(TextStyle::new(size, if near[i] { 650.0 } else { 450.0 }))
                        .color(k.c.text_base),
                ),
        );
    }
    root
}

fn picture(s: &State, id: &str, size: f32) -> Option<rune::Pixels> {
    let url = match s.store.roster.friends.get(id) {
        Some(friend) if !friend.icon_url.is_empty() => friend.icon_url.as_str(),
        _ => s.features.mutual.pictures.get(id)?.as_str(),
    };
    if url.is_empty() {
        return None;
    }
    s.ui.images.get(&s.backend, url, size.max(32.0))
}

/// Which names to write: the focused group first, then the best connected,
/// skipping any that would sit on top of one already written.
pub(super) fn labelled(
    slice: &Slice,
    scale: f32,
    focus: Option<usize>,
    near: &[bool],
) -> Vec<usize> {
    let scene = &slice.scene;
    let shown = |i: &usize| slice.shown.get(*i).copied().unwrap_or(false);
    // Nodes are already ordered by connections.
    let lit = |i: &usize| focus.is_none() || near.get(*i).copied().unwrap_or(false);
    let mut order: Vec<usize> = (0..scene.graph.nodes.len()).filter(shown).filter(lit).collect();
    order.sort_by_key(|i| (Some(*i) != focus, !near.get(*i).copied().unwrap_or(false)));
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let mut out = Vec::new();
    for i in order {
        // Screen points at this zoom.
        let spot = [slice.at[i][0] * scale, (slice.at[i][1] + scene.radius[i]) * scale];
        let chars = scene.graph.nodes[i].label.chars().count().min(20) as f32;
        let crowded = taken
            .iter()
            .any(|p| (p[0] - spot[0]).abs() < 34.0 + chars * 3.0 && (p[1] - spot[1]).abs() < 15.0);
        if crowded && Some(i) != focus {
            continue;
        }
        taken.push(spot);
        out.push(i);
        if out.len() >= 120 {
            break;
        }
    }
    out
}

fn links(s: &State, k: &Kit, scale: f32, focus: Option<usize>, selected: Option<usize>) -> Shape {
    let slice = &s.features.mutual;
    let scene = &slice.scene;
    let base = k.c.bg_base;
    let (quiet, across, active) = if s.dark {
        (rgb(0x242c37), rgb(0x4d5f78), rgb(0x8fa3bd))
    } else {
        (rgb(0xdfe4ea), rgb(0xa3b0c2), rgb(0x64748b))
    };
    let shown: Vec<(usize, usize)> = scene
        .edges
        .iter()
        .copied()
        .filter(|(a, b)| {
            slice.shown.get(*a) == Some(&true) && slice.shown.get(*b) == Some(&true)
        })
        .collect();
    // Fewer pieces per curve as the graph fills up.
    let pieces = match shown.len() {
        0..=1500 => 6,
        1501..=4000 => 3,
        _ => 2,
    };
    let curve = slice.settings.edge_curvature as f32;
    let thin = 1.0 / scale.clamp(0.5, 1.5);
    // A circle looked at alone has only links inside it, so they need not stand back.
    let alone = slice.filters.focused_community.is_some();
    let mut shape = Shape::new();
    // Quiet first, so the links that matter lie on top.
    for layer in 0..3 {
        for &(a, b) in &shown {
            let crossing = scene.community_of[a] != scene.community_of[b];
            let lit = focus.or(selected).is_some_and(|f| f == a || f == b);
            let own = if lit { 2 } else { usize::from(crossing || alone) };
            if own != layer || (slice.cross_only && !crossing && !lit && !alone) {
                continue;
            }
            let (mut color, width) = match own {
                2 => (active, 1.3),
                1 => (across, 0.75),
                _ => (quiet.mix(base, if slice.cross_only { 0.5 } else { 0.0 }), 0.5),
            };
            if focus.is_some() && !lit {
                color = color.mix(base, 0.6);
            }
            let (from, to) = (slice.at[a], slice.at[b]);
            shape = shape.stroke(bend(from, to, curve, pieces), width * thin, color);
        }
    }
    shape
}

/// Points along a shallow arc; a straight line when it need not bend.
pub(super) fn bend(from: [f32; 2], to: [f32; 2], curve: f32, pieces: usize) -> Vec<[f32; 2]> {
    if curve <= 0.001 {
        return vec![from, to];
    }
    let control = [
        (from[0] + to[0]) / 2.0 - (to[1] - from[1]) * curve,
        (from[1] + to[1]) / 2.0 + (to[0] - from[0]) * curve,
    ];
    (0..=pieces)
        .map(|i| {
            let t = i as f32 / pieces as f32;
            let u = 1.0 - t;
            [
                u * u * from[0] + 2.0 * u * t * control[0] + t * t * to[0],
                u * u * from[1] + 2.0 * u * t * control[1] + t * t * to[1],
            ]
        })
        .collect()
}

pub(super) fn select(s: &mut State, id: Option<String>) {
    s.features.mutual.selected = id;
    load::pictures(s);
}
