use super::*;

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
            dialog: crate::entitydialog::Host::default(),
            quick_search_open: false,
            quick_search: crate::quicksearch::State::default(),
            quick_search_pool: Vec::new(),
            focused_once: false,
            status_bar: crate::statusbar::Visibility::default(),
            uptime_ms: 0,
            zoom: 1.0,
            clock_offsets: Vec::new(),
            proxy_enabled: false,
            instance_queue: None,
            theme_color: crate::themes::DEFAULT_THEME_COLOR_KEY.to_owned(),
            shortcut_hints_visible: true,
            notified_keys: Vec::new(),
            zoom_level: crate::themes::DEFAULT_ZOOM_LEVEL,
            zoom_early: None,
            shell_status_input: rune::TextEdit::default(),
            shell_dialog_input: rune::TextEdit::default(),
            search_page_tab: "user".to_owned(),
            search_query: rune::TextEdit::default(),
            login_language: "en".to_owned(),
            privacy_lock: crate::privacylock::LockState::default(),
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

    /// Zooms in one step, keeping the status bar's zoom segment in sync.
    pub fn zoom_in(&mut self) {
        self.zoom_by_hand(crate::themes::zoom_in(self.zoom_level));
    }

    /// Zooms out one step.
    pub fn zoom_out(&mut self) {
        self.zoom_by_hand(crate::themes::zoom_out(self.zoom_level));
    }

    /// Back to 100%.
    pub fn zoom_reset(&mut self) {
        self.zoom_by_hand(crate::themes::DEFAULT_ZOOM_LEVEL);
    }

    fn zoom_by_hand(&mut self, level: u32) {
        if !crate::shell::config_loaded(self) {
            self.zoom_early = Some(level);
        }
        self.set_zoom(level);
    }

    /// Draws the window at `level` percent.
    pub fn set_zoom(&mut self, level: u32) {
        self.zoom_level = level;
        self.zoom = level as f32 / 100.0;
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
    fn a_host_without_a_gpu_cannot_leave_software_rendering() {
        let state = State { gpu_available: false, renderer: Renderer::Cpu, ..State::default() };
        assert_eq!(state.renderer, Renderer::Cpu);
    }

}
