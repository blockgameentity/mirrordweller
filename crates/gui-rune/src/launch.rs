//! Starting the app: the state, the runtime behind it and the window.
//!
//! The desktop binary calls [`run`] from `main`, which on iOS is the app itself; on Android the
//! shared library in `crates/android` calls [`run_mobile`].

use rune::{App, AppSpec, CpuFirst, Tx};
use vrcx_0_platform::mobile::IS_MOBILE;
use vrcx_0_runtime_host_desktop::vr_overlay;

use crate::features::{self, desktop};
use crate::{Renderer, Route, SIZE, State, TITLE, backend, fonts, view};

#[cfg(target_os = "android")]
mod android;

/// Scenes for looking at the design offline, by name.
pub type Scenes = &'static [(&'static str, fn(&mut State))];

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
        crate::i18n::set_language(&language);
    }
    state
}

/// Low enough for the sidebar window; the full layout is designed for 880 by 560.
const MIN_SIZE: (f32, f32) = (320.0, 240.0);

/// Starts the app without the offline scenes, which phones have no command line to ask for.
pub fn run_mobile() {
    run(&[]);
}

/// Starts the app. Returns when its window closes, or on Android once the window is set up.
pub fn run(scenes: Scenes) {
    // Before the first thread starts.
    vrcx_0_host_desktop::memory::keep_small();
    if offline() {
        vrcx_0_host_desktop::offscreen::spare_headset();
    }
    // The VR overlay lives in a second process, so that it cannot take the window down.
    if vr_overlay::helper_asked() {
        desktop::logging::init_stderr();
        vr_overlay::run_helper();
        return;
    }
    rune::text::add_font(fonts::GEIST);
    rune::set_labels(crate::ui::rune_words::words);
    // The title bar, taskbar and Alt+Tab on Windows; elsewhere the package names the icon.
    #[cfg(target_os = "windows")]
    if let Err(error) = rune::set_app_icon(&include_bytes!("../assets/icons/icon.png")[..]) {
        tracing::warn!(%error, "the window icon was not set");
    }
    let spec = AppSpec::<State> {
        min_size: Some(MIN_SIZE),
        families: (fonts::default_families(), "ui-monospace"),
        scenes,
        on_key: Some(crate::shell::window_key),
        ..AppSpec::new(TITLE, SIZE, first_state, view)
    };
    // Before any window: a second launch hands over to the first and ends here.
    if !offline() && !desktop::app::claim_instance() {
        return;
    }
    // The name of the desktop entry, which gives the window its icon on Linux.
    rune::set_app_id(desktop::APP_ID);
    let app = App::new(spec).cpu_first(CpuFirst::Auto);
    if offline() {
        app.run();
        return;
    }
    let handle = app.handle();
    if IS_MOBILE {
        let app = handle.clone();
        vrcx_0_platform::mobile::set_link_opener(move |url| {
            let url = url.to_owned();
            app.update(move |s: &mut State, tx| {
                if let Err(error) = tx.open_url(&url) {
                    s.ui.toasts.error(error.to_string());
                }
            });
        });
    }
    #[cfg(target_os = "android")]
    android::release();
    let started = backend::start(handle.clone());
    let (backend, runtime, failure, warning) = match started {
        Ok(started) => (started.backend, Some(started.runtime), None, started.warning),
        Err(error) => (backend::Backend::default(), None, Some(error.to_string()), None),
    };
    // Lives until the window's loop ends: dropping it stops background work.
    let _runtime = keep(runtime, &backend);
    let software = backend.host().is_some_and(|host| {
        host.storage_get(features::settings::RENDERER_KEY).as_deref() == Some("software")
    });
    let app = if software { app.cpu_first(CpuFirst::Only) } else { app };
    let app = desktop::app::configure(app, &backend);
    let app = app.on_modifiers(crate::shell::modifiers_changed);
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
        state.features.login.starting = failure.is_none();
        state.backend = backend;
        state.ui.images = crate::ui::Images::new(handle);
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

/// Who holds the runtime while the window is open: the caller.
#[cfg(not(target_os = "android"))]
fn keep(
    runtime: Option<tokio::runtime::Runtime>,
    _backend: &backend::Backend,
) -> Option<tokio::runtime::Runtime> {
    runtime
}

/// On Android the app goes on after [`run`] returns, so the process holds it instead.
#[cfg(target_os = "android")]
fn keep(runtime: Option<tokio::runtime::Runtime>, backend: &backend::Backend) {
    android::hold(runtime, backend);
}

/// Runs once the database is checked and upgraded: preferences, services, saved
/// accounts, the last session. On a database that cannot be used, only the
/// preferences, so the screen explaining it is in the user's language.
fn boot(s: &mut State, tx: &mut Tx, usable: bool) {
    features::settings::hydrate(s);
    s.features.login.starting = false;
    if usable {
        backend::start_services(&s.backend);
        features::login::start(s, tx);
        desktop::app::ready(s, tx);
    }
}
