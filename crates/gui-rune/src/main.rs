//! Mirrordweller's window, rendered with Rune. On iOS this binary is the app itself.

#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod scenes;

fn main() {
    vrcx_0_gui_rune::launch::run(scenes::SCENES);
}
