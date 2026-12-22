//! VRCX-0's desktop window, rendered with Rune.

#![forbid(unsafe_code)]

use rune::{App, AppSpec, CpuFirst};
use vrcx_0_gui_rune::{backend, demo, features, hydrate, view, Renderer, Route, State, SIZE, TITLE};

/// Whether to draw without the runtime: a snapshot, a script or a developer who
/// must not touch the real account.
fn offline() -> bool {
    std::env::var_os("VRCX_0_OFFLINE").is_some()
        || std::env::args().any(|arg| matches!(arg.as_str(), "--snap" | "--tree" | "--script"))
}

fn first_state() -> State {
    let mut state = hydrate::load();
    if !state.gpu_available {
        state.renderer = Renderer::Cpu;
    }
    state
}

/// A page with made-up people, for looking at the design offline.
fn demo_page(s: &mut State, route: Route) {
    demo::fill(s);
    s.route = route;
}

fn main() {
    let spec = AppSpec::<State> {
        min_size: Some((880.0, 560.0)),
        scenes: &[
            ("settings", |s| s.route = Route::Settings),
            ("login", |s| {
                s.signed_in = false;
                s.route = Route::Login;
            }),
            ("light", |s| s.dark = false),
            ("demo-now", |s| demo_page(s, Route::FriendLocations)),
            ("demo-instance", |s| demo_page(s, Route::PlayerList)),
            ("demo-timeline", |s| demo_page(s, Route::Feed)),
            ("demo-people", |s| demo_page(s, Route::FriendList)),
            ("demo-inbox", |s| demo_page(s, Route::Notification)),
            ("demo-settings", |s| demo_page(s, Route::Settings)),
            ("collapsed", |s| s.nav_collapsed = true),
        ],
        ..AppSpec::new(TITLE, SIZE, first_state, view)
    };
    let app = App::new(spec).cpu_first(CpuFirst::Auto);
    if offline() {
        app.run();
        return;
    }
    let handle = app.handle();
    // Lives until the window's loop ends: dropping it stops background work.
    let started = backend::start(handle.clone());
    let (backend, _runtime, failure) = match started {
        Ok((backend, runtime)) => (backend, Some(runtime), None),
        Err(error) => (backend::Backend::default(), None, Some(error.to_string())),
    };
    let software = backend.host().is_some_and(|host| {
        host.storage_get(features::settings::RENDERER_KEY).as_deref() == Some("software")
    });
    let app = if software { app.cpu_first(CpuFirst::Only) } else { app };
    if failure.is_none() {
        // Runs once the window has its state: preferences, saved accounts, the last session.
        handle.update(|s, tx| {
            features::settings::hydrate(s);
            features::login::start(s, tx);
        });
    }
    app.init(move || {
        let mut state = first_state();
        state.signed_in = false;
        state.route = Route::Login;
        state.backend = backend;
        state.ui.images = vrcx_0_gui_rune::ui::Images::new(handle);
        if let Some(failure) = failure {
            state.ui.toasts.error(failure);
        }
        state
    })
    .run();
}
