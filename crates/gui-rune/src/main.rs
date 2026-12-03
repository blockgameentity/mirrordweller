//! VRCX-0's desktop window, rendered with Rune.

#![forbid(unsafe_code)]

use rune::{App, AppSpec, CpuFirst};
use vrcx_0_gui_rune::{SIZE, State, TITLE, view};

fn init() -> State {
    // Every page starts from the database, not from an empty shell.
    let mut state = vrcx_0_gui_rune::hydrate::load();
    // A host that reports no adapter starts on the CPU renderer and cannot
    // leave it: the settings toggle is disabled there.
    if !state.gpu_available {
        state.renderer = vrcx_0_gui_rune::Renderer::Cpu;
    }
    state
}

fn main() {
    let spec = AppSpec::<State> {
        scenes: &[
            ("settings", |s| s.route = vrcx_0_gui_rune::Route::Settings),
            ("cpu", |s| {
                s.route = vrcx_0_gui_rune::Route::Settings;
                s.renderer = vrcx_0_gui_rune::Renderer::Cpu;
            }),
            ("login", |s| {
                s.signed_in = false;
                s.route = vrcx_0_gui_rune::Route::Login;
            }),
            ("light", |s| s.dark = false),
            ("collapsed", |s| s.nav_collapsed = true),
        ],
        ..AppSpec::new(TITLE, SIZE, init, view)
    };
    App::new(spec)
        // Software rendering is selectable in Settings; this is the default it
        // starts from. `CpuFirst::Auto` keeps Rune's own CPU-painted first frame.
        .cpu_first(CpuFirst::Auto)
        .run();
}
