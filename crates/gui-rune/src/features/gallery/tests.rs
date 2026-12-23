//! Draws both pages in their states. With `GUI_SHOTS=<dir>` also writes PNGs.

use rune::{Env, Runtime};
use serde_json::json;

use super::state::Menu;
use super::{intake, viewer};
use crate::gallery::{Tab, UploadTarget};
use crate::state::{Route, State};

type Step = fn(&mut State, &mut rune::Tx);

fn editor(s: &mut State, target: UploadTarget) {
    let image = crate::features::media::picture(9, 960, 540);
    intake::show(s, target, "scene.png", Vec::new(), image, [960.0, 540.0]);
}

fn steps() -> Vec<(&'static str, Route, Step)> {
    const G: Route = Route::Gallery;
    const I: Route = Route::Inventory;
    vec![
        ("banners", G, |_, _| {}),
        ("icons", G, |s, _| s.features.gallery.tab = Tab::Icons),
        ("prints", G, |s, _| s.features.gallery.tab = Tab::Prints),
        ("selected", G, |s, _| {
            s.features.gallery.tab = Tab::Prints;
            s.features.gallery.selected =
                ["prnt_demo-0", "prnt_demo-1", "prnt_demo-2"].map(str::to_owned).into();
        }),
        ("dropping", G, |s, _| s.features.gallery.dropping = true),
        ("menu", G, |s, _| {
            s.features.gallery.menu = Some(Menu {
                id: "file_demo-gallery-10".into(),
                at: rune::PointerPress { x: 300.0, y: 300.0 },
            });
        }),
        ("viewer", G, |s, _| {
            let place = super::state::Place::Files(Tab::Gallery);
            let item = s.features.gallery.shelf(place).map(|shelf: &super::state::Shelf| shelf.items[0].clone());
            if let Some(item) = item {
                viewer::open(s, place, &item);
            }
        }),
        ("crop", G, |s, _| editor(s, UploadTarget::Gallery)),
        ("crop-print", G, |s, _| {
            s.features.gallery.tab = Tab::Prints;
            editor(s, UploadTarget::Prints);
        }),
        ("emoji", I, |s, _| {
            s.features.gallery.category = 0;
        }),
        ("crop-emoji", I, |s, _| {
            editor(s, UploadTarget::Emojis);
            s.features.gallery.emoji.is_animated = true;
        }),
        ("items", I, |s, _| s.features.gallery.category = 2),
        ("cosmetics", I, |s, _| s.features.gallery.category = 3),
        ("details", I, |s, _| {
            s.features.gallery.category = 3;
            let place = super::state::place(s, Route::Inventory);
            if let Some(place) = place {
                let item = s.features.gallery.shelf(place).map(|shelf: &super::state::Shelf| shelf.items[0].clone());
                if let Some(item) = item {
                    viewer::open(s, place, &item);
                }
            }
        }),
        ("redeem", I, |s, _| {
            s.features.gallery.redeem = Some(rune::TextEdit::new("ABCD-1234".to_owned()));
        }),
        ("empty", I, |s, _| {
            s.features.gallery.category = 1;
            s.features.gallery.shelves.values_mut().for_each(|shelf| shelf.items = Default::default());
        }),
    ]
}

#[test]
fn every_state_draws() {
    let out = std::env::var("GUI_SHOTS").ok();
    let only = std::env::var("GUI_ONLY").unwrap_or_default();
    for (name, route, step) in steps() {
        for (suffix, size, dark) in
            [("", (1280.0, 800.0), true), ("-narrow", (880.0, 560.0), false)]
        {
            let mut s = State::default();
            crate::demo::fill(&mut s);
            if let Some(session) = &mut s.store.session {
                session.user = json!({"$isVRCPlus": true});
            }
            s.dark = dark;
            s.route = route;
            let mut window = Runtime::new(s, crate::view, size, Env::new(true, 1.0));
            window.frame(0.0);
            window.update(step);
            window.frame(0.5);
            window.frame(1.0);
            window.frame(2.0);
            if let Some(dir) = out.as_deref().filter(|_| name.contains(&only)) {
                write(&mut window, size, &format!("{dir}/gallery-{name}{suffix}.png"));
            }
        }
    }
}

fn write(window: &mut Runtime<State>, size: (f32, f32), file: &str) {
    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};
    let gpu = Gpu::try_new(Gpu::instance(), None).expect("gpu");
    let mut renderer = Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT).expect("renderer");
    let (width, height) = (size.0 as u32, size.1 as u32);
    let target = Offscreen::new(&gpu.device, width, height);
    renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, window);
    write_png(std::path::Path::new(file), width, height, &target.read(&gpu.device)).expect("png");
}

#[test]
fn the_crop_frame_answers_the_wheel_the_handles_and_the_knob() {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    s.route = Route::Gallery;
    editor(&mut s, UploadTarget::Gallery);
    let mut window = Runtime::new(s, crate::view, (1280.0, 800.0), Env::new(true, 1.0));
    let draw = |window: &mut Runtime<State>| {
        window.frame(0.5);
        window.frame(0.4);
    };
    let crop = |window: &Runtime<State>| window.state.features.gallery.editor.as_ref().unwrap().crop;
    draw(&mut window);

    let (x, y) = window.find("gallery-crop").expect("the picture");
    window.wheel_event(rune::WheelEvent::new(0.0, 50.0).at(x, y));
    draw(&mut window);
    assert!(crop(&window).zoom > 1.1, "{:?}", crop(&window));

    // The bottom right corner, dragged towards the middle.
    let (cx, cy) = window.find("crop-handle-3").expect("a corner");
    window.pointer_down(cx, cy);
    window.pointer_move(cx - 60.0, cy - 45.0);
    window.pointer_up(cx - 60.0, cy - 45.0);
    draw(&mut window);
    let sized = crop(&window).frame_scale;
    assert!(sized < 0.9 && sized > 0.3, "{sized}");

    // The knob, taken a quarter of the way round the frame.
    let (kx, ky) = window.find("crop-knob").expect("the knob");
    let (px, py) = window.find("gallery-crop").unwrap();
    let to = (px + (py - ky), py);
    window.pointer_down(kx, ky);
    window.pointer_move(to.0, to.1);
    window.pointer_up(to.0, to.1);
    draw(&mut window);
    let angle = crop(&window).angle;
    assert!((angle - 90.0).abs() <= 1.0, "{angle} from {kx},{ky} about {px},{py}");
    let editor = window.state.features.gallery.editor.as_ref().unwrap();
    assert_eq!(editor.angle_field.value(), Some(f64::from(angle)));

    // The arrows, on whatever was last clicked.
    let press = |window: &mut Runtime<State>, target: &str, key: rune::Key| {
        let (x, y) = window.find(target).expect(target);
        window.pointer_down(x, y);
        window.pointer_up(x, y);
        window.key(rune::KeyEvent { key, mods: rune::Mods::default() });
        draw(window);
    };
    press(&mut window, "crop-knob", rune::Key::Home);
    assert_eq!(crop(&window).angle, 0.0);
    press(&mut window, "crop-knob", rune::Key::Right);
    assert_eq!(crop(&window).angle, 1.0);
    press(&mut window, "crop-knob", rune::Key::Home);

    let before = crop(&window).frame_scale;
    press(&mut window, "crop-handle-7", rune::Key::Right);
    assert!((crop(&window).frame_scale - before - 0.02).abs() < 1e-4, "{:?}", crop(&window));
    press(&mut window, "crop-handle-7", rune::Key::Left);
    assert!((crop(&window).frame_scale - before).abs() < 1e-4);

    let before = crop(&window).pan;
    press(&mut window, "gallery-crop", rune::Key::Left);
    assert!(crop(&window).pan[0] < before[0], "{:?}", crop(&window));
}
