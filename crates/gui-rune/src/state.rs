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

impl State {
    /// `ServersSegment`'s "no issue" test: the indicator is missing or `none`.
    #[must_use]
    pub fn server_status_ok(&self) -> bool {
        self.server_indicator
            .as_deref()
            .is_none_or(|indicator| indicator == "none")
    }
}

impl Renderer {
    /// Flips to the other renderer.
    ///
    /// A machine with no usable GPU cannot go back to [`Renderer::Gpu`], so the
    /// flip is refused there: the caller keeps what it had.
    #[must_use]
    pub fn toggled(self, gpu_available: bool) -> Self {
        match (self, gpu_available) {
            (Self::Gpu, _) => Self::Cpu,
            (Self::Cpu, true) => Self::Gpu,
            (Self::Cpu, false) => Self::Cpu,
        }
    }

    /// Label for the settings row.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gpu => "Hardware acceleration",
            Self::Cpu => "Software rendering",
        }
    }

    /// The Rune `CpuFirst` mode this renderer maps to.
    ///
    /// Software rendering means "stay on the CPU painter and never hand over";
    /// hardware acceleration means "let Rune decide", which is its own default
    /// (`Auto`) and keeps the CPU-painted first frame on every platform.
    #[must_use]
    pub fn cpu_first(self) -> rune::CpuFirst {
        match self {
            Self::Gpu => rune::CpuFirst::Auto,
            Self::Cpu => rune::CpuFirst::Only,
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
    /// The panel draws its rows at the compact height.
    pub side_panel_compact: bool,
    /// The signed-in user's name, for the panel's self header.
    pub side_panel_self_name: String,
    /// The entity dialog store: the open dialog and its trail.
    pub dialog: crate::entitydialog::Host,
    /// The quick search dialog is open.
    pub quick_search_open: bool,
    /// The quick search dialog's own state.
    pub quick_search: crate::quicksearch::State,
    /// Every row the dialog searches.
    pub quick_search_pool: Vec<crate::quicksearch::Result>,
    /// The last transient notice, shown in the settings pane and the status bar.
    pub last_notice: Option<String>,
    /// Whether the root has claimed keyboard focus once.
    pub focused_once: bool,
    /// Which status bar segments the user shows.
    pub status_bar: crate::statusbar::Visibility,
    /// `vrcStatus.indicator`: `none` means the servers are operational.
    pub server_indicator: Option<String>,
    /// Milliseconds since the app started, for the uptime segment.
    pub uptime_ms: i64,
    /// Window zoom, for the zoom segment.
    pub zoom: f32,
    /// Extra clock offsets, in minutes from UTC.
    pub clock_offsets: Vec<i32>,
    /// The VRChat connection label, for the vrchat segment.
    pub connection: String,
    pub steamvr_running: bool,
    pub proxy_enabled: bool,
    pub realtime_connected: bool,
    /// The position in an instance queue, when one is joined.
    pub instance_queue: Option<u32>,
    /// Rendered as the now-playing segment.
    pub now_playing: Option<String>,
    pub servers_online: bool,
    /// The theme colour key, from [`crate::themes::THEME_COLOR_CONFIG`].
    pub theme_color: String,
    /// The open title bar menu (`app` or `help`), as `AppMenuBar` tracks it.
    pub titlebar_menu: Option<String>,
    /// The zoom level in percent, clamped by [`crate::themes::clamp_zoom`].
    pub zoom_level: u32,
    /// The moderation records the table draws.
    pub moderation_rows: Vec<ModerationEntry>,
    // --- page data -------------------------------------------------------
    pub feed_rows: Vec<EntryRow>,
    pub feed_density: crate::feed::Density,
    /// `feedViewMode`: `table` or `columns`.
    pub feed_view_mode: String,
    /// The active `FeedFilter` values the toolbar chips show.
    pub feed_filters: Vec<String>,
    /// The `groupedFriendsOnly` leading chip.
    pub feed_favorites_only: bool,
    /// The `feedSearch` draft the toolbar's field edits.
    pub feed_search: rune::TextEdit,
    /// The `dateFrom`/`dateTo` range the toolbar filters on.
    pub feed_date_from: rune::TextEdit,
    pub feed_date_to: rune::TextEdit,
    /// The `view.feed.columns.*` sort's direction.
    pub feed_sort_ascending: bool,
    /// The sorted feed column, as `DataTableSortButton` tracks the sort.
    pub feed_sorted_column: Option<String>,
    /// The direction the sorted feed column is drawn with.
    pub feed_sorted_descending: bool,
    /// The feed table's `DataTablePagination` state.
    pub feed_pagination: crate::pagination::Pagination,
    /// The saved `FeedColumnConfig` list the columns view draws.
    pub feed_columns: Vec<crate::feedcolumns::Column>,
    /// The selected column, as `FeedColumnsMode` tracks it.
    pub feed_column: String,
    /// `feedColumnDensity`: `compact` or `dense`.
    pub feed_column_density: String,
    /// `onboarding_welcome_seen`: the first-run tip has been dismissed.
    pub feed_welcome_seen: bool,
    /// The record whose expanded row is open, and its diff data.
    pub feed_expanded: Option<crate::feedexpanded::Expanded>,
    /// The absolute index of that record in `feed_rows`, so a second press on
    /// the same row closes it.
    pub feed_expanded_index: Option<usize>,
    /// The diff each feed record expands into, keyed by its index in
    /// `feed_rows`; the row press copies the entry into `feed_expanded`.
    pub feed_diffs: Vec<(usize, crate::feedexpanded::Expanded)>,
    /// Whether the host can ingest the VRChat log, which the tip offers.
    pub game_log_import_supported: bool,
    /// `FeedLoadStatus`: `idle`, `running` or `error`, which the empty body reads.
    pub feed_load_status: String,
    /// `isSearching`: the box shows its spinner instead of its magnifier.
    pub feed_searching: bool,
    /// The box's dropdown is open.
    pub feed_search_open: bool,
    /// The friends the feed is scoped to, as the box's chips show them.
    pub feed_scope: Vec<String>,
    /// `isFavoritesLoaded`: the favorites the only-filtered feed waits for.
    pub feed_favorites_loaded: bool,
    /// The ids of the table columns the view menu has hidden.
    pub table_hidden_columns: Vec<String>,
    /// The view menu's panel is open.
    pub table_columns_open: bool,
    /// `columnOrderLocked`: the user has pinned the column order.
    pub table_column_order_locked: bool,
    pub friends: Vec<FriendRow>,
    pub game_log_rows: Vec<SessionRow>,
    pub instance_rows: Vec<EntryRow>,
    pub player_rows: Vec<crate::playerlist::Row>,
    pub player_scope: crate::playerlist::Scope,
    pub player_filter_query: String,
    pub search_tab: crate::searchsizes::Tab,
    pub search_sizes: crate::searchsizes::PageSizes,
    pub search_rows: Vec<EntryRow>,
    /// The search page's tab, as `searchPageTab` keys it (`user`..`hot`).
    pub search_page_tab: String,
    /// The search page's query field.
    pub search_query: rune::TextEdit,
    /// Whether the current tab has run a search.
    pub search_searched: bool,
    /// The rows the search returned.
    pub search_results: Vec<crate::searchpage::ResultRow>,
    /// The user tab's `sortByLastLoggedIn` view option.
    pub search_sort_by_last_logged_in: bool,
    /// The world tab's `includeCommunityLabs` view option.
    pub search_include_community_labs: bool,
    pub browse_rows: Vec<EntryRow>,
    pub favorite_rows: Vec<FavoriteRow>,
    pub favorite_sort: String,
    pub favorite_density: String,
    /// The trimmed, lowercased query the page filters on.
    pub favorite_search: String,
    /// The query's live text field.
    pub favorite_search_input: rune::TextEdit,
    /// `name` or `tag`, the field the search matches.
    pub favorite_search_mode: String,
    /// The group the rail has selected; `*` is every group.
    pub favorite_group: String,
    /// The rows the selection bar acts on.
    pub favorite_selected: Vec<String>,
    pub group_rows: Vec<GroupRow>,
    pub group_order: Vec<String>,
    pub notification_rows: Vec<NotificationRow>,
    pub avatar_rows: Vec<AvatarRow>,
    /// Seven days of twenty-four hours, the activity heatmap input.
    pub activity_hours: Vec<i64>,
    pub mutual_graph: crate::mutual::Graph,
    pub mutual_query: String,
    pub mutual_min_degree: i64,
    pub moderation_query: String,
    pub gallery_tab: &'static str,
    pub gallery_density: String,
    pub gallery_rows: Vec<FileRow>,
    pub inventory_category: &'static str,
    pub inventory_tab: &'static str,
    pub inventory_rows: Vec<EntryRow>,
    pub screenshot_rows: Vec<FileRow>,
    pub screenshot_timeline: Vec<crate::inventory::TimelineRow>,
    pub log_entries: Vec<crate::vrchatlog::Entry>,
    pub log_levels: Vec<String>,
    pub log_query: String,
    pub log_case_sensitive: bool,
    pub log_regex: bool,
    pub log_follow_latest: bool,
    pub log_current_file: String,
    pub chatbox_pages: Vec<crate::chatbox::Page>,
    pub chatbox_draft: String,
    pub community_themes: Vec<ThemeRow>,
    pub dashboard_widgets: Vec<serde_json::Value>,
    // --- login page ------------------------------------------------------
    /// The manual sign-in form.
    pub login_form: crate::login::LoginForm,
    /// The validation errors the last submit produced.
    pub login_errors: crate::login::LoginErrors,
    /// Whether the page shows the form rather than the saved accounts.
    pub login_manual: bool,
    /// Whether a sign-in is in flight.
    pub login_submitting: bool,
    /// The saved credentials the page lists.
    pub saved_accounts: Vec<crate::login::SavedAccount>,
    /// The account currently signed in, so it can switch without a password.
    pub active_saved_user_id: String,
    /// The account whose removal is in flight.
    pub login_deleting: Option<String>,
    /// The QR panel is open instead of the password fields.
    pub login_qr_open: bool,
    /// The form is preparing an account with no saved password.
    pub login_prepared_account: bool,
    /// The locale the language picker selected.
    pub login_language: String,
    /// The VRChat service status the page's alert reads.
    pub server_status: crate::login::ServerStatus,
    // --- assistant -------------------------------------------------------
    /// The assistant dialog's sessions, transcript and composer.
    pub assistant: crate::assistant::Chat,
    // --- privacy lock ----------------------------------------------------
    /// The lock's phase, its dialog and its form.
    pub privacy_lock: crate::privacylock::LockState,
    // --- tools page ------------------------------------------------------
    /// The tools page's search field.
    pub tools_search: rune::TextEdit,
    /// The tools pinned to quick access, by catalog key.
    pub tools_quick_access: Vec<String>,
    /// The most recently opened tools, newest first.
    pub tools_recent: Vec<String>,
    // --- settings page ---------------------------------------------------
    /// The sidebar draws each row's `1`–`9` shortcut badge.
    pub shortcut_hints_visible: bool,
    /// Sidebar keys whose row shows an unseen-notification dot.
    pub notified_keys: Vec<String>,
    /// The settings tab the page shows, as the manifest keys it.
    pub settings_tab: String,
    /// The settings page's search field.
    pub settings_query: rune::TextEdit,
    /// Every preference value the manifest rows toggle, by `prefKey`.
    pub settings_toggles: crate::settingspage::Toggles,
    // --- favorite import page --------------------------------------------
    /// The import page's store.
    pub favorite_import: crate::favoriteimport::ImportStore,
    /// The VRChat favorite groups the page can import into.
    pub favorite_remote_groups: Vec<crate::favoriteimport::RemoteGroup>,
    /// The local favorite groups the page can import into.
    pub favorite_local_groups: Vec<crate::favoriteimport::LocalGroup>,
}

#[path = "state_split.rs"]
mod split;
pub use split::*;