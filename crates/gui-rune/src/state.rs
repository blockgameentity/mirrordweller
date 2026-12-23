//! Shell state: which route is shown, how the sidebar is arranged, and which
//! renderer the window draws with.

#[path = "state_route.rs"]
mod route_part;
pub use route_part::*;

/// Which renderer the window draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// The default: the GPU draws, the CPU paints the first frames and idle.
    Gpu,
    /// Software rendering only, for machines or drivers where the GPU path
    /// misbehaves.
    Cpu,
}

impl Renderer {

    /// Label for the settings row.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gpu => "Hardware acceleration",
            Self::Cpu => "Software rendering",
        }
    }

}

/// The shell's state.
#[derive(Debug, Clone)]
pub struct State {
    /// The shared runtime; offline in tests and snapshots.
    pub backend: crate::backend::Backend,
    /// Session, friends, favourites and connection, as the runtime reports them.
    pub store: crate::store::Store,
    /// Toasts, the confirm dialog, pictures and open menus.
    pub ui: crate::ui::Ui,
    /// What each feature remembers.
    pub features: crate::features::Slices,
    /// Route currently shown.
    pub route: Route,
    /// Whether a session exists. Without one only [`Route::Login`] renders.
    pub signed_in: bool,
    /// Sidebar collapses to icons.
    pub nav_collapsed: bool,
    /// Dark theme.
    pub dark: bool,
    /// Renderer in use.
    pub renderer: Renderer,
    /// Whether this machine has a usable GPU. A software-only host forces
    /// [`Renderer::Cpu`] and disables the toggle.
    pub gpu_available: bool,
    /// Whether the settings surface is open inside the content pane.
    pub show_group_instances: bool,
    /// The sidebar layout: stored preferences resolved into rows.
    pub nav: crate::nav::NavModel,
    /// The keyboard shortcut dialog is open.
    pub shortcuts_open: bool,
    /// `windowAlwaysOnTop`: the window stays above the others.
    pub window_always_on_top: bool,
    /// `windowDisplayMode === 'sidebar'`: the compact window mode.
    pub window_sidebar_mode: bool,
    /// Whether notifications were all marked seen, which the title bar's bell
    /// badge reads.
    pub notification_unseen: usize,
    /// Community theme layers are suppressed (theme safe mode).
    pub theme_safe_mode: bool,
    /// The right-hand friends side panel is showing.
    pub side_panel_open: bool,
    /// The side panel's tabs, normalised from the stored layout.
    pub side_panel_layout: Vec<crate::sidepanel::TabItem>,
    /// The tab the panel has selected.
    pub side_panel_tab: String,
    /// The panel's filter field.
    pub side_panel_filter: rune::TextEdit,
    /// The entity dialog store: the open dialog and its trail.
    pub dialog: crate::entitydialog::Host,
    /// The quick search dialog is open.
    pub quick_search_open: bool,
    /// The quick search dialog's own state.
    pub quick_search: crate::quicksearch::State,
    /// Every row the dialog searches.
    pub quick_search_pool: Vec<crate::quicksearch::Result>,
    /// Whether the root has claimed keyboard focus once.
    pub focused_once: bool,
    /// Which status bar segments the user shows.
    pub status_bar: crate::statusbar::Visibility,
    /// Milliseconds since the app started, for the uptime segment.
    pub uptime_ms: i64,
    /// Window zoom, for the zoom segment.
    pub zoom: f32,
    /// Extra clock offsets, in minutes from UTC.
    pub clock_offsets: Vec<i32>,
    pub proxy_enabled: bool,
    /// The position in an instance queue, when one is joined.
    pub instance_queue: Option<u32>,
    /// The theme colour key, from [`crate::themes::THEME_COLOR_CONFIG`].
    pub theme_color: String,
    /// The zoom level in percent, clamped by [`crate::themes::clamp_zoom`].
    pub zoom_level: u32,
    /// The status text being typed in the side dock.
    pub shell_status_input: rune::TextEdit,
    /// The one text typed in a shell dialog: a name, a proxy address.
    pub shell_dialog_input: rune::TextEdit,
    /// The search page's tab, as `searchPageTab` keys it (`user`..`hot`).
    pub search_page_tab: String,
    /// The search page's query field.
    pub search_query: rune::TextEdit,
    // --- login page ------------------------------------------------------
    /// The locale the language picker selected.
    pub login_language: String,
    // --- assistant -------------------------------------------------------
    /// The assistant dialog's sessions, transcript and composer.
    pub assistant: crate::assistant::Chat,
    // --- privacy lock ----------------------------------------------------
    /// The lock's phase, its dialog and its form.
    pub privacy_lock: crate::privacylock::LockState,
    // --- tools page ------------------------------------------------------
    // --- settings page ---------------------------------------------------
    /// The sidebar draws each row's `1`–`9` shortcut badge.
    pub shortcut_hints_visible: bool,
    /// Sidebar keys whose row shows an unseen-notification dot.
    pub notified_keys: Vec<String>,
    // --- favorite import page --------------------------------------------
}

#[path = "state_part.rs"]
mod defaults;
