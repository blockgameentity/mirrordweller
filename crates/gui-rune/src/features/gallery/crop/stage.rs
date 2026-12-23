//! The picture under its crop frame: drag to move it, the wheel to zoom, the
//! handles to size the frame and the knob above it to turn the picture.

use rune::{Cursor, Drag, El, Key, KeyEvent, Phase, col, el};
use rune_kit::Kit;

use super::editor::{Crop, Editor, ZOOM_MAX};
use super::change;
use super::raster;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const WIDTH: f32 = 420.0;
/// Room around the picture for the handles, and above it for the knob.
const EDGE: f32 = 8.0;
const GUTTER: f32 = 30.0;
/// The frame's short edge stays at least this long on screen.
const LEAST: f32 = 56.0;
const CORNER: f32 = 12.0;
const KNOB: f32 = 22.0;
/// Between the knob and the frame.
const KNOB_GAP: f32 = 6.0;

/// Sizes on screen, in points.
#[derive(Clone, Copy)]
struct Layout {
    /// The largest frame, which is also the stage.
    stage: [f32; 2],
    frame: [f32; 2],
    /// Points per source pixel.
    scale: f32,
}

fn layout(editor: &Editor, tallest: f32) -> Layout {
    let aspect = editor.aspect;
    let width = WIDTH.min(tallest * aspect);
    let stage = [width, width / aspect];
    let crop = editor.crop;
    let frame = [stage[0] * crop.frame_scale, stage[1] * crop.frame_scale];
    Layout { stage, frame, scale: frame[0] / crop.frame(editor.size, aspect)[0] }
}

fn wrap(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

fn pan(editor: &mut Editor, drag: &Drag, scale: f32) {
    match drag.phase {
        Phase::Down => editor.grab = editor.crop.pan,
        _ => {
            editor.crop.pan =
                [editor.grab[0] + drag.dx / scale, editor.grab[1] + drag.dy / scale];
        }
    }
}

/// `side` is -1, 0 or 1 on each axis, from the frame's middle. The frame stays
/// centred, so it grows twice as fast as the pointer moves.
fn resize(editor: &mut Editor, drag: &Drag, side: [f32; 2], at: Layout) {
    if drag.phase == Phase::Down {
        editor.grab_value = editor.crop.frame_scale;
        return;
    }
    let from = editor.grab_value;
    let [w, h] = [at.stage[0] * from, at.stage[1] * from];
    let grown = if side[1] == 0.0 {
        from + 2.0 * drag.dx * side[0] / at.stage[0]
    } else if side[0] == 0.0 {
        from + 2.0 * drag.dy * side[1] / at.stage[1]
    } else {
        // Along the diagonal of that corner.
        let v = [side[0] * w / 2.0, side[1] * h / 2.0];
        from * (1.0 + (drag.dx * v[0] + drag.dy * v[1]) / (v[0] * v[0] + v[1] * v[1]))
    };
    let least = LEAST / at.stage[0].min(at.stage[1]);
    let (size, aspect) = (editor.size, editor.aspect);
    editor.crop.resize(grown, least, size, aspect);
}

fn turn(editor: &mut Editor, drag: &Drag, frame: [f32; 2]) {
    if drag.phase == Phase::Down {
        editor.grab_value = editor.crop.angle;
        return;
    }
    // From the frame's middle to the pointer, at the press and now.
    let out = frame[1] / 2.0 + KNOB_GAP + KNOB / 2.0;
    let pressed = [drag.start_x - drag.w / 2.0, drag.start_y - drag.h / 2.0 - out];
    let now = [pressed[0] + drag.dx, pressed[1] + drag.dy];
    let by = now[1].atan2(now[0]) - pressed[1].atan2(pressed[0]);
    editor.crop.angle = wrap(editor.grab_value + by.to_degrees()).round();
}

fn zoom(s: &mut State, factor: f32, x: f32, y: f32, at: Layout) {
    let from_middle = [x - at.stage[0] / 2.0, y - at.stage[1] / 2.0];
    change(s, |e| {
        let (size, aspect) = (e.size, e.aspect);
        e.crop.zoom_at(factor, from_middle, at.scale, size, aspect);
    });
}

/// Which way an arrow key points.
fn arrow(event: &KeyEvent) -> Option<[f32; 2]> {
    match event.key {
        Key::Left => Some([-1.0, 0.0]),
        Key::Right => Some([1.0, 0.0]),
        Key::Up => Some([0.0, -1.0]),
        Key::Down => Some([0.0, 1.0]),
        _ => None,
    }
}

/// Arrows move the picture; with Shift, further.
fn pan_key(s: &mut State, event: &KeyEvent, scale: f32) -> bool {
    let Some(way) = arrow(event) else { return false };
    let step = if event.mods.shift { 50.0 } else { 10.0 } / scale;
    change(s, |e| {
        e.crop.pan[0] += way[0] * step;
        e.crop.pan[1] += way[1] * step;
    });
    true
}

/// An arrow away from the frame's middle grows it, one towards it shrinks it.
fn resize_key(s: &mut State, event: &KeyEvent, side: [f32; 2], at: Layout) -> bool {
    let Some(way) = arrow(event) else { return false };
    let out = way[0] * side[0] + way[1] * side[1];
    if out == 0.0 {
        return false;
    }
    let step = if event.mods.shift { 0.1 } else { 0.02 };
    change(s, |e| {
        let (size, aspect) = (e.size, e.aspect);
        let least = LEAST / at.stage[0].min(at.stage[1]);
        e.crop.resize(e.crop.frame_scale + out.signum() * step, least, size, aspect);
    });
    true
}

/// Arrows turn by a degree, with Shift by fifteen; Home stands it upright.
fn turn_key(s: &mut State, event: &KeyEvent) -> bool {
    let step = if event.mods.shift { 15.0 } else { 1.0 };
    let by = match arrow(event) {
        Some([x, y]) => (x - y) * step,
        None if event.key == Key::Home => 0.0,
        None => return false,
    };
    change(s, |e| e.crop.angle = if by == 0.0 { 0.0 } else { wrap(e.crop.angle + by) });
    true
}

/// The picture, dimmed outside the frame.
fn picture(k: &Kit, editor: &Editor, at: Layout) -> El {
    let Layout { stage, frame, scale } = at;
    let source = [stage[0] / scale, stage[1] / scale];
    let crop: Crop = editor.crop;
    let [left, top] = [(stage[0] - frame[0]) / 2.0, (stage[1] - frame[1]) / 2.0];
    let dim = k.c.page.alpha(0.65);
    let shade = |x: f32, y: f32, w: f32, h: f32| el().absolute(x, y).size(w, h).fill(dim);
    el()
        .key("gallery-crop")
        .absolute(EDGE, GUTTER)
        .size(stage[0], stage[1])
        .fill(k.c.surface_raised)
        .clip_rounded(4.0)
        .cursor(Cursor::Grab)
        .label(i18n::t("ui.gallery.crop_frame", "Drag to move the picture"))
        .child(raster::placed(&editor.shown, editor.size, source, scale, &crop))
        .child(shade(0.0, 0.0, stage[0], top))
        .child(shade(0.0, top + frame[1], stage[0], top))
        .child(shade(0.0, top, left, frame[1]))
        .child(shade(left + frame[0], top, left, frame[1]))
        .child(el().absolute(left, top).size(frame[0], frame[1]).border(1.0, k.c.text_base))
        .focusable(true)
        .on_key(move |s: &mut State, event: &KeyEvent, _tx| pan_key(s, event, scale))
        .on_drag(move |s: &mut State, drag, _tx| change(s, |e| pan(e, drag, scale)))
        .on_wheel(move |s: &mut State, event, _tx| {
            if event.precise && !event.mods.ctrl {
                change(s, |e| {
                    e.crop.pan[0] += event.dx / scale;
                    e.crop.pan[1] += event.dy / scale;
                });
            } else {
                zoom(s, (event.dy.clamp(-60.0, 60.0) * 0.004).exp(), event.x, event.y, at);
            }
            true
        })
        .on_magnify(move |s: &mut State, event, _tx| {
            zoom(s, 1.0 + event.delta, event.x, event.y, at);
            true
        })
}

fn handles(k: &Kit, at: Layout) -> Vec<El> {
    let Layout { stage, frame, .. } = at;
    let middle = [EDGE + stage[0] / 2.0, GUTTER + stage[1] / 2.0];
    let sides: [([f32; 2], Cursor); 8] = [
        ([-1.0, -1.0], Cursor::ResizeNwse),
        ([1.0, -1.0], Cursor::ResizeNesw),
        ([-1.0, 1.0], Cursor::ResizeNesw),
        ([1.0, 1.0], Cursor::ResizeNwse),
        ([0.0, -1.0], Cursor::ResizeNs),
        ([0.0, 1.0], Cursor::ResizeNs),
        ([-1.0, 0.0], Cursor::ResizeEw),
        ([1.0, 0.0], Cursor::ResizeEw),
    ];
    sides
        .into_iter()
        .enumerate()
        .map(|(n, (side, cursor))| {
            let [w, h] = match side {
                [0.0, _] => [28.0, CORNER],
                [_, 0.0] => [CORNER, 28.0],
                _ => [CORNER, CORNER],
            };
            let grip = match side {
                [0.0, _] => [24.0, 4.0],
                [_, 0.0] => [4.0, 24.0],
                _ => [10.0, 10.0],
            };
            el()
                .key(format!("crop-handle-{n}"))
                .absolute(
                    middle[0] + side[0] * frame[0] / 2.0 - w / 2.0,
                    middle[1] + side[1] * frame[1] / 2.0 - h / 2.0,
                )
                .size(w, h)
                .center()
                .cursor(cursor)
                .label(i18n::t("ui.gallery.crop_resize", "Drag to size the frame"))
                .child(el().size(grip[0], grip[1]).fill(k.c.text_base).radius(2.0))
                .focusable(true)
                .on_key(move |s: &mut State, event: &KeyEvent, _tx| resize_key(s, event, side, at))
                .on_drag(move |s: &mut State, drag, _tx| change(s, |e| resize(e, drag, side, at)))
        })
        .collect()
}

fn knob(k: &Kit, at: Layout) -> El {
    let Layout { stage, frame, .. } = at;
    let top = GUTTER + (stage[1] - frame[1]) / 2.0;
    el()
        .key("crop-knob")
        .absolute(EDGE + stage[0] / 2.0 - KNOB / 2.0, top - KNOB - KNOB_GAP)
        .size(KNOB, KNOB)
        .center()
        .fill(k.c.surface_raised)
        .border(1.0, k.c.border_strong)
        .radius(KNOB / 2.0)
        .cursor(Cursor::Grab)
        .label(i18n::t("ui.gallery.crop_turn", "Drag to turn the picture"))
        .child(rune::icon(&icons::REFRESH_CW, 12.0).color(k.c.text_base))
        .focusable(true)
        .on_key(|s: &mut State, event: &KeyEvent, _tx| turn_key(s, event))
        .on_drag(move |s: &mut State, drag, _tx| change(s, |e| turn(e, drag, frame)))
}

pub fn view(k: &Kit, editor: &Editor, tallest: f32) -> El {
    let at = layout(editor, tallest);
    let stage = el()
        .size(at.stage[0] + 2.0 * EDGE, at.stage[1] + GUTTER + EDGE)
        .child(picture(k, editor, at))
        .children(handles(k, at))
        .child(knob(k, at));
    col().w_full().items_center().child(stage)
}

/// The largest zoom the slider goes to.
pub fn most_zoom(min: f32) -> f32 {
    ZOOM_MAX.max(min * super::editor::ZOOM_STEP)
}
