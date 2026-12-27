//! Drawing the graph around one person, with its states, build hint and the
//! layout settings.

use std::hash::{DefaultHasher, Hash, Hasher};

use rune::{col, el, row, text, El, Shape, SurfaceFit, TextStyle, Tx};
use rune_kit::{Button, ButtonVariant, Canvas, IconButton, Kit, Spinner};

use super::canvas::{on_screen_scale, bend, shorten};
use super::communities::circle_color;
use super::person::{Built, Person};
use super::view::key;
use super::{fetch, person_labels, settings};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;
use crate::ui::kit::rgb;

/// Room round the graph for the names that reach past the outer dots.
const EDGE: f32 = 32.0;

/// The graph of the person last given to [`super::person_prepare`], `height`
/// points tall and as wide as its parent. Nothing for anyone else.
pub fn person_view(s: &State, k: &Kit, id: &str, height: f32) -> El {
    let person = &s.features.mutual.person;
    let mut out = col().key("mutual-person").w_full().gap(6.0);
    let ready = (person.center.id == id).then_some(person.built.as_deref()).flatten();
    let fetching = s.features.mutual.progress.running();
    if ready.is_some_and(|built| built.needs_build) && !fetching {
        out = out.child(row().child(
            Button::new(i18n::display("mutual_graph_hint.build"))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(|s: &mut State, tx: &mut Tx| {
                    crate::shell::go(s, Route::ChartsMutual, tx);
                    fetch::fetch_now(s, tx);
                })
                .build(k)
                .key("mutual-person-build"),
        ));
    }
    let mut stage = el()
        .key("mutual-person-stage")
        .w_full()
        .h(height)
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .clip_rounded(8.0)
        .on_layout(|s: &mut State, rect| {
            s.features.mutual.person.pane = [rect[2], rect[3]];
        });
    stage = match ready {
        Some(built) => stage.child(drawing(s, k, built, height).absolute(0.0, 0.0)),
        None if person.center.id == id && !person.error.is_empty() => stage.center().child(
            text(person.error.clone()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap(),
        ),
        None => stage.center().child(Spinner::new().build(k)),
    };
    if person.center.id == id {
        stage = stage.child(
            IconButton::new(&icons::SETTINGS)
                .variant(rune_kit::IconButtonVariant::GhostMuted)
                .label(key("settings.title"))
                .help(key("settings.title"))
                .on_press(|s: &mut State| {
                    let person = &mut s.features.mutual.person;
                    person.settings_open = !person.settings_open;
                })
                .build(k)
                .key("mutual-person-settings")
                .absolute((person.pane[0] - 38.0).max(0.0), 6.0),
        );
        if person.settings_open {
            stage = stage.child(panel(s, k, person, height));
        }
    }
    out.child(stage)
}

fn panel(s: &State, k: &Kit, person: &Person, height: f32) -> El {
    let width = 280.0_f32.min((person.pane[0] - 16.0).max(160.0));
    col()
        .key("mutual-person-panel")
        .absolute((person.pane[0] - width - 8.0).max(0.0), 44.0)
        .w(width)
        .h((height - 52.0).max(120.0))
        .padding(12.0)
        .gap(12.0)
        .radius(8.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_muted)
        .scroll(rune::ScrollSpec::default())
        .children((0..4).map(|at| settings::slider(s, k, at, width - 24.0)))
        .child(
            Button::new(key("settings.reset_defaults"))
                .variant(ButtonVariant::Neutral)
                .on_press(settings::reset)
                .build(k)
                .key("mutual-person-reset"),
        )
}

fn url<'a>(s: &'a State, id: &str) -> &'a str {
    match s.features.mutual.person.images.get(id) {
        Some(url) => url,
        None => s.store.roster.friends.get(id).map_or("", |f| f.icon_url.as_str()),
    }
}

fn drawing(s: &State, k: &Kit, built: &Built, height: f32) -> El {
    let person = &s.features.mutual.person;
    let pane = [if person.pane[0] > 1.0 { person.pane[0] } else { 480.0 }, height];
    let now = on_screen_scale(&person.zoom.0, built.size, pane, EDGE);
    let step = (now.ln() / 0.2).round();
    let scale = (step * 0.2).exp();
    let pictures: Vec<_> = built
        .scene
        .graph
        .nodes
        .iter()
        .map(|n| s.ui.images.get(&s.backend, url(s, &n.id), 40.0))
        .collect();
    let mut hasher = DefaultHasher::new();
    (std::ptr::from_ref(built) as usize, person.hovered, step as i32, s.dark).hash(&mut hasher);
    s.features.mutual.settings.edge_curvature.to_bits().hash(&mut hasher);
    pictures.iter().for_each(|p| p.is_some().hash(&mut hasher));
    let body = rune::memo("mutual-person-drawing", hasher.finish(), || {
        content(s, k, built, scale, &pictures)
    });
    Canvas::new(|s: &mut State| &mut s.features.mutual.person.zoom.0, built.size, body)
        .key("mutual-person-graph")
        .label(i18n::t("ui.mutual.graph", "Mutual friends graph"))
        .padding(EDGE)
        .min_scale(0.08)
        .max_scale(5.0)
        .grows(true)
        .build(&person.zoom.0, pane)
        .size(pane[0], pane[1])
}

fn content(
    s: &State,
    k: &Kit,
    built: &Built,
    scale: f32,
    pictures: &[Option<rune::Pixels>],
) -> El {
    let scene = &built.scene;
    let at = &built.at;
    let focus = s.features.mutual.person.hovered;
    let near = |i: usize| focus.is_none_or(|f| f == i || scene.neighbors[f].contains(&i));
    let base = k.c.bg_base;
    let (quiet, active) = if s.dark {
        (rgb(0x2f3947), rgb(0x8fa3bd))
    } else {
        (rgb(0xd3d9e1), rgb(0x64748b))
    };
    let curve = s.features.mutual.settings.edge_curvature as f32;
    let mut lines = Shape::new();
    for &(a, b) in &scene.edges {
        let lit = focus.is_some_and(|f| f == a || f == b);
        let color = if lit { active } else if focus.is_some() { quiet.mix(base, 0.6) } else { quiet };
        let width = if lit { 1.3 } else { 0.6 } / scale.clamp(0.5, 1.5);
        lines = lines.stroke(bend(at[a], at[b], curve, 5), width, color);
    }
    let [width, height] = built.size;
    let mut root = el()
        .size(width, height)
        .child(rune::canvas(lines).absolute(0.0, 0.0).size(width, height));
    for (i, node) in scene.graph.nodes.iter().enumerate() {
        let community = scene.community_of[i];
        let circle = scene.communities.get(community);
        let mut color = match circle {
            _ if i == 0 => k.c.icon_accent,
            found => circle_color(community, found.is_some_and(|c| c.named), s.dark),
        };
        if !near(i) {
            color = color.mix(base, 0.72);
        }
        let radius = scene.radius[i] * if focus == Some(i) { 1.55 } else { 1.0 };
        let size = radius * 2.0;
        let [x, y] = at[i];
        let (id, name) = (node.id.clone(), node.label.clone());
        let status = super::card::status(node);
        let tooltip = match circle.filter(|c| c.named) {
            Some(c) => format!("{} · {} · {status}", node.label, c.label),
            None => format!("{} · {status}", node.label),
        };
        let mut dot = el()
            .key(format!("person-node-{}", node.id))
            .absolute(x - radius, y - radius)
            .size(size, size)
            .radius(radius)
            .label(node.label.clone())
            .help(tooltip)
            .on_hover_change(move |s: &mut State, on, _: &mut Tx| {
                let person = &mut s.features.mutual.person;
                if on {
                    person.hovered = Some(i);
                } else if person.hovered == Some(i) {
                    person.hovered = None;
                }
            });
        // The person themselves is already open.
        if i > 0 {
            dot = dot.role("button").on_press_tx(move |s: &mut State, tx: &mut Tx| {
                crate::shell::inspect(s, Kind::User, &id, &name, tx);
            });
        }
        dot = match pictures[i].as_ref().filter(|_| !crate::mutual::is_unavailable(node)) {
            Some(pixels) => dot
                .clip_rounded(radius)
                .border((radius * 0.18).max(1.5), color)
                .child(el().size(size, size).radius(radius).pixels_fit(pixels, SurfaceFit::Fill)),
            None => dot.fill(color),
        };
        root = root.child(dot);
    }
    // The names there is room for, or those of whoever the pointer is on.
    for i in person_labels::written(scene, at, scale, focus) {
        let [x, y] = at[i];
        let size = 11.0 / scale;
        root = root.child(
            el().absolute(x - 70.0 / scale, y + scene.radius[i] + 1.0)
                .size(140.0 / scale, size * 1.4)
                .center()
                .child(
                    text(shorten(&scene.graph.nodes[i].label))
                        .font(TextStyle::new(size, if i == 0 { 650.0 } else { 450.0 }))
                        .color(k.c.text_base),
                ),
        );
    }
    root
}

