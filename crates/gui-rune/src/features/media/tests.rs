//! Draws the page in its states. With `GUI_SHOTS=<dir>` also writes PNGs.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::state::Mode;
use super::{load, menu, print_view, share_view, viewer};
use crate::state::{Route, State};

type Step = fn(&mut State, &mut rune::Tx);

fn steps() -> Vec<(&'static str, Step)> {
    vec![
        ("timeline", |_, _| {}),
        ("selected", |s, _| {
            let shown = s.features.media.grid.shown.clone();
            s.features.media.library.selected =
                shown.iter().take(3).map(|shot| shot.path.clone()).collect();
        }),
        ("viewer", |s, tx| {
            let path = s.features.media.grid.shown[0].path.clone();
            viewer::open(s, &path, tx);
            let shot = s.features.media.grid.shown[0].clone();
            let meta = serde_json::to_value(&shot.metadata).unwrap_or_default();
            s.features.media.detail.meta =
                Some(std::sync::Arc::new(super::detail_load::parse(&meta, &meta)));
            s.features.media.detail.loading = false;
        }),
        ("results", |s, _| {
            s.features.media.search.scope.text = "Miru".into();
            s.features.media.search.found = s.features.media.library.images.clone();
            s.features.media.library.mode = Mode::Results;
            super::refresh(s);
        }),
        ("results-list", |s, _| {
            s.features.media.search.scope.text = "Miru".into();
            s.features.media.search.found = s.features.media.library.images.clone();
            s.features.media.search.list = true;
            s.features.media.library.mode = Mode::Results;
            super::refresh(s);
        }),
        ("suggest", |s, _| s.ui.toggle("media-suggest")),
        ("worlds", |s, _| {
            s.features.media.library.folder = super::model::WORLDS.into();
            super::refresh(s);
        }),
        ("favorites", |s, _| {
            s.features.media.library.folder = super::model::FAVORITES.into();
            super::refresh(s);
        }),
        ("print", |s, _| {
            let path = s.features.media.grid.shown[4].path.clone();
            print_view::open(s, vec![path.clone()]);
            let facts = vrcx_0_core::screenshots::ScreenshotShareFacts {
                path,
                world_id: Some("wrld_x".into()),
                world_name: Some("Midnight Rooftop".into()),
                world_author_name: Some("Oda".into()),
                author_name: Some("You".into()),
                captured_at_ms: 1_790_000_000_000,
                people: vec!["Miru".into(), "Kestrel".into(), "Nim".into(), "Tavi".into()],
                player_count: Some(12),
                stay: None,
            };
            if let Some(open) = &mut s.features.media.print.open {
                open.facts = std::sync::Arc::new(vec![facts]);
                open.note = rune::TextEdit::new("First night on the roof".to_owned());
            }
        }),
        ("webhooks", |s, _| super::share_manage::open(s)),
        ("webhook-form", |s, _| {
            super::share_manage::open(s);
            if let Some(manage) = &mut s.features.media.share.manage {
                manage.draft = Some(Default::default());
            }
        }),
        ("send", |s, _| {
            s.features.media.share.targets = std::sync::Arc::new(vec![
                vrcx_0_core::screenshots::ScreenshotShareTarget {
                    id: "1".into(),
                    name: "Photo album".into(),
                    url_hint: "discord.com/\u{2026}ab12".into(),
                    fields: Default::default(),
                    quick: true,
                    invalid: false,
                },
            ]);
            let path = s.features.media.grid.shown[0].path.clone();
            share_view::open(s, vec![path], None);
        }),
        ("menu", |s, _| {
            s.features.media.menu = Some(menu::Open {
                path: s.features.media.grid.shown[0].path.clone(),
                at: rune::PointerPress { x: 300.0, y: 260.0 },
            });
        }),
        ("empty", |s, _| {
            s.features.media.library.images = Default::default();
            super::refresh(s);
        }),
        ("reopened", |s, tx| load::opened(s, tx)),
    ]
}

#[test]
fn every_state_draws() {
    let out = std::env::var("GUI_SHOTS").ok();
    let only = std::env::var("GUI_ONLY").unwrap_or_default();
    for (name, step) in steps() {
        for (suffix, size, dark) in
            [("", (1280.0, 800.0), true), ("-narrow", (880.0, 560.0), false)]
        {
            let mut s = State::default();
            crate::demo::fill(&mut s);
            s.dark = dark;
            s.route = Route::ScreenshotMetadata;
            let mut window = Runtime::new(s, crate::view, size, Env::new(true, 1.0));
            window.frame(0.0);
            window.update(step);
            window.frame(0.5);
            window.frame(1.0);
            window.frame(2.0);
            if let Some(dir) = out.as_deref().filter(|_| name.contains(&only)) {
                write(
                    &mut window,
                    size,
                    &format!("{dir}/media-{name}{suffix}.png"),
                );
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

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(3.0);
}

#[test]
fn typing_a_search_offers_people_and_a_press_takes_one() {
    let mut state = State::default();
    crate::demo::fill(&mut state);
    state.route = Route::ScreenshotMetadata;
    let name = state.features.media.library.people.first().expect("demo people").name.clone();
    let id = state.features.media.library.people[0].id.clone();
    let mut rt = Runtime::new(state, crate::view, (1280.0, 800.0), Env::new(true, 1.0));
    rt.frame(1.0);
    rt.frame(2.0);
    press(&mut rt, "media-search");
    let at = rt.find("media-search");
    assert!(rt.has_focus(), "no focus after pressing {at:?}");
    for c in name.chars() {
        rt.key(KeyEvent { key: Key::Text(c.to_string()), mods: Mods::default() });
    }
    rt.frame(4.0);
    let search = &rt.state.features.media.search;
    assert!(!search.draft.text.is_empty(), "nothing typed");
    assert!(search.suggesting, "not offering");
    let row = format!("suggest-{id}");
    assert!(rt.find(&row).is_some(), "no suggestion while typing");
    // Held for a while: the list must still be there on release.
    let (x, y) = rt.find(&row).expect("row");
    rt.pointer_down(x, y);
    rt.frame(6.0);
    rt.pointer_up(x, y);
    rt.frame(7.0);
    assert_eq!(rt.state.features.media.search.scope.people, [id]);
}
