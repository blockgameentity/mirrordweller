use super::*;

/// A file or media row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileRow {
    pub id: String,
    pub name: String,
    pub size: f64,
    pub created: String,
}

/// A community theme row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThemeRow {
    pub id: String,
    pub name: String,
    pub author: String,
    pub color: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            backend: crate::backend::Backend::default(),
            store: crate::store::Store::default(),
            ui: crate::ui::Ui::default(),
            features: crate::features::Slices::default(),
            route: Route::Feed,
            signed_in: true,
            nav_collapsed: false,
            dark: true,
            renderer: Renderer::Gpu,
            gpu_available: true,
            show_group_instances: true,
            nav: crate::nav::NavModel::default_model(),
            shortcuts_open: false,
            window_always_on_top: false,
            window_sidebar_mode: false,
            notification_unseen: 0,
            theme_safe_mode: false,
            side_panel_open: true,
            side_panel_layout: crate::sidepanel::default_layout(),
            side_panel_tab: "friends".to_owned(),
            side_panel_filter: rune::TextEdit::default(),
            side_panel_compact: false,
            side_panel_self_name: String::new(),
            dialog: crate::entitydialog::Host::default(),
            quick_search_open: false,
            quick_search: crate::quicksearch::State::default(),
            quick_search_pool: Vec::new(),
            last_notice: None,
            focused_once: false,
            status_bar: crate::statusbar::Visibility::default(),
            server_indicator: None,
            uptime_ms: 0,
            zoom: 1.0,
            clock_offsets: Vec::new(),
            connection: "Not signed in".to_owned(),
            steamvr_running: false,
            proxy_enabled: false,
            realtime_connected: false,
            instance_queue: None,
            now_playing: None,
            servers_online: true,
            theme_color: crate::themes::DEFAULT_THEME_COLOR_KEY.to_owned(),
            titlebar_menu: None,
            shortcut_hints_visible: true,
            notified_keys: Vec::new(),
            zoom_level: crate::themes::DEFAULT_ZOOM_LEVEL,
            moderation_rows: Vec::new(),
            feed_rows: Vec::new(),
            feed_density: crate::feed::DEFAULT_DENSITY,
            feed_view_mode: "table".to_owned(),
            feed_filters: Vec::new(),
            feed_favorites_only: false,
            feed_search: rune::TextEdit::default(),
            feed_date_from: rune::TextEdit::default(),
            feed_date_to: rune::TextEdit::default(),
            feed_sort_ascending: true,
            feed_sorted_column: None,
            feed_sorted_descending: true,
            feed_pagination: crate::pagination::Pagination::default(),
            feed_columns: Vec::new(),
            feed_column: String::new(),
            feed_column_density: "compact".to_owned(),
            feed_welcome_seen: false,
            feed_expanded: None,
            feed_expanded_index: None,
            feed_diffs: Vec::new(),
            game_log_import_supported: true,
            feed_load_status: "idle".to_owned(),
            feed_searching: false,
            feed_search_open: false,
            feed_scope: Vec::new(),
            feed_favorites_loaded: true,
            table_hidden_columns: Vec::new(),
            table_columns_open: false,
            table_column_order_locked: false,
            friends: Vec::new(),
            game_log_rows: Vec::new(),
            instance_rows: Vec::new(),
            player_rows: Vec::new(),
            player_scope: crate::playerlist::Scope::All,
            player_filter_query: String::new(),
            search_tab: crate::searchsizes::Tab::User,
            search_sizes: crate::searchsizes::PageSizes::default(),
            search_rows: Vec::new(),
            search_page_tab: "user".to_owned(),
            search_query: rune::TextEdit::default(),
            search_searched: false,
            search_results: Vec::new(),
            search_sort_by_last_logged_in: false,
            search_include_community_labs: false,
            browse_rows: Vec::new(),
            favorite_rows: Vec::new(),
            favorite_sort: "date".to_owned(),
            favorite_density: "standard".to_owned(),
            favorite_search: String::new(),
            favorite_search_input: rune::TextEdit::default(),
            favorite_search_mode: "name".to_owned(),
            favorite_group: "*".to_owned(),
            favorite_selected: Vec::new(),
            group_rows: Vec::new(),
            group_order: Vec::new(),
            notification_rows: Vec::new(),
            avatar_rows: Vec::new(),
            activity_hours: Vec::new(),
            mutual_graph: crate::mutual::Graph::default(),
            mutual_query: String::new(),
            mutual_min_degree: 0,
            moderation_query: String::new(),
            gallery_tab: "gallery",
            gallery_density: "standard".to_owned(),
            gallery_rows: Vec::new(),
            inventory_category: "emojis",
            inventory_tab: "custom",
            inventory_rows: Vec::new(),
            screenshot_rows: Vec::new(),
            screenshot_timeline: Vec::new(),
            log_entries: Vec::new(),
            log_levels: crate::vrchatlog::LEVELS.iter().map(|l| (*l).to_owned()).collect(),
            log_query: String::new(),
            log_case_sensitive: false,
            log_regex: false,
            log_follow_latest: true,
            log_current_file: String::new(),
            chatbox_pages: Vec::new(),
            chatbox_draft: String::new(),
            community_themes: Vec::new(),
            dashboard_widgets: Vec::new(),
            login_form: crate::login::LoginForm::default(),
            login_errors: crate::login::LoginErrors::default(),
            login_manual: false,
            login_submitting: false,
            saved_accounts: Vec::new(),
            active_saved_user_id: String::new(),
            login_deleting: None,
            login_qr_open: false,
            login_prepared_account: false,
            login_language: "en".to_owned(),
            server_status: crate::login::ServerStatus::default(),
            assistant: crate::assistant::Chat::default(),
            privacy_lock: crate::privacylock::LockState::default(),
            tools_search: rune::TextEdit::default(),
            tools_quick_access: Vec::new(),
            tools_recent: Vec::new(),
            settings_tab: "system".to_owned(),
            settings_query: rune::TextEdit::default(),
            settings_toggles: crate::settingspage::Toggles::new(),
            favorite_import: crate::favoriteimport::ImportStore::default(),
            favorite_remote_groups: Vec::new(),
            favorite_local_groups: Vec::new(),
        }
    }
}

impl State {
    /// Effective route: a signed-out window only shows the login page.
    #[must_use]
    pub fn visible_route(&self) -> Route {
        if self.signed_in {
            self.route
        } else {
            Route::Login
        }
    }

    /// Navigates, ignoring the attempt to open a protected route while signed
    /// out and silently normalising every other route.
    pub fn navigate(&mut self, route: Route) {
        if !self.signed_in && !crate::nav::is_public(route) {
            self.route = Route::Login;
            return;
        }
        self.route = route;
        if let Some(section) = crate::section::Section::of(route) {
            self.ui.last_in_section.insert(section, route);
        }
    }

    /// Where a fresh session starts.
    #[must_use]
    pub fn landing_route(&self) -> Route {
        if self.route == Route::Login { Route::FriendLocations } else { self.route }
    }

    /// Flips the renderer, honouring a host without a GPU.
    pub fn toggle_renderer(&mut self) {
        self.renderer = self.renderer.toggled(self.gpu_available);
    }

    /// Opens or closes the quick search dialog, keeping its own state in step
    /// with the shell's flag.
    pub fn toggle_quick_search(&mut self) {
        self.quick_search_open = !self.quick_search_open;
        if self.quick_search_open {
            self.quick_search.open();
            let pool = self.quick_search_pool.clone();
            self.quick_search.refresh(&pool);
        } else {
            self.quick_search.close();
        }
        // The shell flag is the one the dialog's own state also reports.
        self.quick_search_open = self.quick_search.open;
    }

    /// Opens the route at a sidebar position, as `nav-position` (`Mod+1`..`Mod+9`)
    /// does: positions count the visible rows, folders flattened, and only
    /// apply once a session exists.
    pub fn navigate_to_position(&mut self, position: usize) {
        if !self.signed_in {
            return;
        }
        let entries = crate::nav::shortcut_entries(&self.nav.menu);
        let Some((_, item)) = entries.iter().find(|(n, _)| *n == position) else {
            return;
        };
        if let Some(route) = item.route {
            self.navigate(route);
        }
    }

    /// Applies a theme colour key, ignoring unknown ones.
    pub fn set_theme_color(&mut self, key: &str) {
        if crate::themes::theme_color(key).is_some() {
            self.theme_color = key.to_owned();
        }
    }

    /// Zooms in one step, keeping the status bar's zoom segment in sync.
    pub fn zoom_in(&mut self) {
        self.zoom_level = crate::themes::zoom_in(self.zoom_level);
        self.zoom = self.zoom_level as f32 / 100.0;
    }

    /// Zooms out one step.
    pub fn zoom_out(&mut self) {
        self.zoom_level = crate::themes::zoom_out(self.zoom_level);
        self.zoom = self.zoom_level as f32 / 100.0;
    }

    /// Opens the user dialog for `id`, seeded with the row's own facts.
    pub fn open_user_dialog(&mut self, id: &str, display_name: &str, status: &str, location: &str) {
        let mut active = crate::entitydialog::Active {
            kind: crate::entitydialog::Kind::User,
            entity_id: id.to_owned(),
            title: display_name.to_owned(),
            description: location.to_owned(),
            tab: "info".to_owned(),
            facts: vec![
                ("Status".to_owned(), status.to_owned()),
                ("Location".to_owned(), location.to_owned()),
            ],
            rows: Vec::new(),
            counts: Vec::new(),
            own: false,
            extra: false,
        };
        active.tab = crate::entitydialog::resolve_tab_value(&active.tabs(), "info", "info");
        self.dialog.open_with(active);
    }

    /// Rebuilds the sidebar from stored preferences.
    pub fn apply_stored_nav(&mut self, stored: Option<&serde_json::Value>, notification_center: bool) {
        self.nav = crate::nav::NavModel::from_stored(stored, notification_center);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_has_a_unique_slug() {
        let mut seen = std::collections::BTreeSet::new();
        for route in Route::ALL {
            let slug = route.slug();
            assert!(slug.as_path().starts_with('/'), "{:?}", route);
            assert!(seen.insert(slug.as_key()), "duplicate slug {:?}", route);
        }
        assert_eq!(seen.len(), Route::ALL.len());
    }

    #[test]
    fn a_signed_out_window_only_shows_login() {
        let mut state = State { signed_in: false, ..State::default() };
        assert_eq!(state.visible_route(), Route::Login);
        state.navigate(Route::Settings);
        assert_eq!(state.route, Route::Login);
        state.navigate(Route::Login);
        assert_eq!(state.route, Route::Login);
    }

    #[test]
    fn a_signed_in_window_navigates_anywhere() {
        let mut state = State::default();
        for route in Route::ALL {
            state.navigate(route);
            assert_eq!(state.route, route);
        }
    }

    #[test]
    fn the_renderer_toggles_between_gpu_and_cpu() {
        let mut state = State::default();
        assert_eq!(state.renderer, Renderer::Gpu);
        state.toggle_renderer();
        assert_eq!(state.renderer, Renderer::Cpu);
        state.toggle_renderer();
        assert_eq!(state.renderer, Renderer::Gpu);
    }

    #[test]
    fn a_host_without_a_gpu_cannot_leave_software_rendering() {
        let mut state = State { gpu_available: false, renderer: Renderer::Cpu, ..State::default() };
        state.toggle_renderer();
        assert_eq!(state.renderer, Renderer::Cpu);
        assert_eq!(Renderer::Cpu.toggled(false), Renderer::Cpu);
        // Going to the CPU is always allowed.
        assert_eq!(Renderer::Gpu.toggled(false), Renderer::Cpu);
    }

    #[test]
    fn cpu_first_follows_the_renderer() {
        assert_eq!(Renderer::Cpu.cpu_first(), rune::CpuFirst::Only);
        assert_eq!(Renderer::Gpu.cpu_first(), rune::CpuFirst::Auto);
    }
}
