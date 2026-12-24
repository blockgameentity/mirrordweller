//! Mirrordweller's desktop window, rendered with Rune.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod scenes;

use rune::{App, AppSpec, CpuFirst, Tx};
use vrcx_0_gui_rune::{backend, features::{self, desktop}, fonts, view, Renderer, Route, State, SIZE, TITLE};

/// Whether to draw without the runtime: a snapshot, a script or a developer who
/// must not touch the real account.
fn offline() -> bool {
    std::env::var_os("VRCX_0_OFFLINE").is_some()
        || std::env::args().any(|arg| matches!(arg.as_str(), "--snap" | "--tree" | "--script"))
}

fn first_state() -> State {
    let mut state = State::default();
    if !state.gpu_available {
        state.renderer = Renderer::Cpu;
    }
    // The snapshot flag alone only tells Rune; the palette is ours.
    let mut args = std::env::args();
    if offline() && args.any(|arg| arg == "--theme") {
        state.dark = args.next().as_deref() != Some("light");
    }
    // To look at a translation: VRCX_0_LANGUAGE=ja … --snap out.png
    if let (true, Ok(language)) = (offline(), std::env::var("VRCX_0_LANGUAGE")) {
        vrcx_0_gui_rune::i18n::set_language(&language);
    }
    state
}

/// Low enough for the sidebar window; the full layout is designed for 880 by 560.
const MIN_SIZE: (f32, f32) = (320.0, 240.0);

fn main() {
    // Before the first thread starts.
    vrcx_0_host_desktop::memory::keep_small();
    rune::text::add_font(fonts::GEIST);
    rune::set_labels(vrcx_0_gui_rune::ui::rune_words::words);
    // The title bar, taskbar and Alt+Tab on Windows; elsewhere the package names the icon.
    #[cfg(target_os = "windows")]
    if let Err(error) = rune::set_app_icon(&include_bytes!("../assets/icons/icon.png")[..]) {
        tracing::warn!(%error, "the window icon was not set");
    }
    let spec = AppSpec::<State> {
        min_size: Some(MIN_SIZE),
        families: (fonts::default_families(), "ui-monospace"),
        scenes: scenes::SCENES,
        on_key: Some(vrcx_0_gui_rune::shell::window_key),
        ..AppSpec::new(TITLE, SIZE, first_state, view)
    };
    // Before any window: a second launch hands over to the first and ends here.
    if !offline() && !desktop::app::claim_instance() {
        return;
    }
    let app = App::new(spec).cpu_first(CpuFirst::Auto);
    if offline() {
        app.run();
        return;
    }
    let handle = app.handle();
    // Lives until the window's loop ends: dropping it stops background work.
    let started = backend::start(handle.clone());
    let (backend, _runtime, failure, warning) = match started {
        Ok(started) => (started.backend, Some(started.runtime), None, started.warning),
        Err(error) => (backend::Backend::default(), None, Some(error.to_string()), None),
    };
    let software = backend.host().is_some_and(|host| {
        host.storage_get(features::settings::RENDERER_KEY).as_deref() == Some("software")
    });
    let app = if software { app.cpu_first(CpuFirst::Only) } else { app };
    let app = desktop::app::configure(app, &backend);
    let app = app.on_modifiers(vrcx_0_gui_rune::shell::modifiers_changed);
    if failure.is_none() {
        // Runs once the window has its state: preferences, saved accounts, the last session.
        handle.update(|s, _tx| {
            desktop::app::watch_signals(s);
            features::maintenance::after_database(s, boot);
        });
    }
    app.init(move || {
        let mut state = first_state();
        state.signed_in = false;
        state.route = Route::Login;
        state.backend = backend;
        state.ui.images = vrcx_0_gui_rune::ui::Images::new(handle);
        if let Some(warning) = warning {
            state.ui.toasts.error(warning);
        }
        if let Some(failure) = failure {
            state.ui.toasts.error(failure);
        }
        state
    })
    .run();
}

/// Runs once the database is checked and upgraded: preferences, services, saved
/// accounts, the last session. On a database that cannot be used, only the
/// preferences, so the screen explaining it is in the user's language.
fn boot(s: &mut State, tx: &mut Tx, usable: bool) {
    features::settings::hydrate(s);
    if usable {
        backend::start_services(&s.backend);
        features::login::start(s, tx);
        desktop::app::ready(s, tx);
    }
}
