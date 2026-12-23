//! Guards the crate boundaries by reading cargo metadata and sources.

mod application;
mod composition;
mod contracts;
mod desktop_host;
mod errors;
mod gui_blocking;
mod gui_boundaries;
mod gui_paths;
mod gui_sources;
mod lock_order;
mod path_guards;
mod persistence_scan;
mod support;
