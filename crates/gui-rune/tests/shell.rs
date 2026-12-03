//! Headless checks on the shell: click nav, toggle the renderer, sign out.

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use vrcx_0_gui_rune::{Renderer, Route, State, view};

fn runtime(state: State) -> Runtime<State> {
    Runtime::new(state, view, (1280.0, 800.0), Env::new(true, 2.0))
}

fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not in the tree"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn the_shell_renders_its_chrome() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    for key in [
        "titlebar",
        "sidebar",
        "content",
        "status-bar",
        "nav-collapse",
        "nav-feed",
        "nav-friends-locations",
        "nav-folder-default-folder-favorites",
        "nav-favorite-worlds",
    ] {
        assert!(rt.find(key).is_some(), "{key} is missing");
    }
}

#[test]
fn a_nav_row_navigates() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    assert_eq!(rt.state.route, Route::Feed);
    click(&mut rt, "nav-game-log");
    assert_eq!(rt.state.route, Route::GameLog);
    click(&mut rt, "nav-notification");
    assert_eq!(rt.state.route, Route::Notification);
    // A row inside a folder navigates too.
    click(&mut rt, "nav-favorite-groups");
    assert_eq!(rt.state.route, Route::FavoriteGroups);
}

#[test]
fn the_collapse_button_flips_the_sidebar() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    assert!(!rt.state.nav_collapsed);
    click(&mut rt, "nav-collapse");
    assert!(rt.state.nav_collapsed);
    click(&mut rt, "nav-collapse");
    assert!(!rt.state.nav_collapsed);
}

#[test]
fn the_settings_page_offers_the_renderer_toggle() {
    let mut rt = runtime(State { route: Route::Settings, ..State::default() });
    rt.frame(0.0);
    assert!(rt.find("renderer-toggle").is_some());
    assert!(rt.find("renderer-card").is_some());
    assert_eq!(rt.state.renderer, Renderer::Gpu);
    click(&mut rt, "renderer-toggle");
    assert_eq!(rt.state.renderer, Renderer::Cpu);
    click(&mut rt, "renderer-toggle");
    assert_eq!(rt.state.renderer, Renderer::Gpu);
}

#[test]
fn a_gpu_less_host_stays_on_the_cpu_renderer() {
    let mut rt = runtime(State {
        route: Route::Settings,
        renderer: Renderer::Cpu,
        gpu_available: false,
        ..State::default()
    });
    rt.frame(0.0);
    // The control is still in the tree so the reason is visible.
    assert!(rt.find("renderer-toggle").is_some());
    click(&mut rt, "renderer-toggle");
    assert_eq!(rt.state.renderer, Renderer::Cpu);
}

#[test]
fn the_theme_and_group_instance_rows_toggle() {
    let mut rt = runtime(State { route: Route::Settings, ..State::default() });
    rt.frame(0.0);
    assert!(rt.state.dark);
    click(&mut rt, "theme-toggle");
    assert!(!rt.state.dark);
    assert!(rt.state.show_group_instances);
    click(&mut rt, "group-instances-toggle");
    assert!(!rt.state.show_group_instances);
}

#[test]
fn a_signed_out_window_shows_login_and_ignores_nav_rows() {
    let mut rt = runtime(State {
        signed_in: false,
        route: Route::Feed,
        ..State::default()
    });
    rt.frame(0.0);
    assert_eq!(rt.state.visible_route(), Route::Login);
    // The first sidebar row is on screen; a signed-out window refuses it.
    click(&mut rt, "nav-feed");
    assert_eq!(rt.state.route, Route::Login);
    assert_eq!(rt.state.visible_route(), Route::Login);
}

fn press(rt: &mut Runtime<State>, key: Key, cmd: bool, shift: bool, alt: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods { cmd, shift, alt, ctrl: false, logo: false },
    });
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

fn text_key(s: &str) -> Key {
    Key::Text(s.to_owned())
}

#[test]
fn mod_comma_opens_settings_and_mod_b_collapses_the_sidebar() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    press(&mut rt, text_key(","), true, false, false);
    assert_eq!(rt.state.route, Route::Settings);
    assert!(!rt.state.nav_collapsed);
    press(&mut rt, text_key("b"), true, false, false);
    assert!(rt.state.nav_collapsed);
    press(&mut rt, text_key("b"), true, false, false);
    assert!(!rt.state.nav_collapsed);
}

#[test]
fn a_digit_navigates_by_sidebar_position() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    // Position 3 is `game-log` in the default layout.
    press(&mut rt, text_key("3"), true, false, false);
    assert_eq!(rt.state.route, Route::GameLog);
    // Position 8 reaches into the favorites folder.
    press(&mut rt, text_key("8"), true, false, false);
    assert_eq!(rt.state.route, Route::FavoriteFriends);
    // A position past the end changes nothing.
    press(&mut rt, text_key("9"), true, false, false);
    assert_eq!(rt.state.route, Route::FavoriteGroups);
}

#[test]
fn the_shortcut_dialog_opens_and_closes() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    assert!(rt.find("shortcuts-dialog").is_none());
    press(&mut rt, text_key("/"), true, false, false);
    assert!(rt.state.shortcuts_open);
    assert!(rt.find("shortcuts-dialog").is_some());
    assert!(rt.find("shortcut-group-shortcuts.group.general").is_some());
    assert!(rt.find("shortcut-app_menu.quick_search").is_some());
    click(&mut rt, "shortcuts-close");
    assert!(!rt.state.shortcuts_open);
    assert!(rt.find("shortcuts-dialog").is_none());
}

#[test]
fn theme_safe_mode_flips_and_reports() {
    let mut rt = runtime(State { route: Route::Settings, ..State::default() });
    rt.frame(0.0);
    press(&mut rt, text_key("t"), true, true, true);
    assert!(rt.state.theme_safe_mode);
    assert_eq!(
        rt.state.last_notice.as_deref(),
        Some("shortcuts.theme_safe_mode_on")
    );
    assert!(rt.find("notice").is_some());
    press(&mut rt, text_key("t"), true, true, true);
    assert!(!rt.state.theme_safe_mode);
    assert_eq!(
        rt.state.last_notice.as_deref(),
        Some("shortcuts.theme_safe_mode_off")
    );
}

#[test]
fn the_status_bar_shows_what_is_visible() {
    let mut state = State {
        signed_in: true,
        uptime_ms: 3_725_000,
        zoom: 1.5,
        clock_offsets: vec![540, -300],
        connection: "Connected".to_owned(),
        now_playing: Some("Song".to_owned()),
        instance_queue: Some(4),
        realtime_connected: true,
        steamvr_running: true,
        ..State::default()
    };
    // The uptime is off by default, as `DEFAULT_VISIBILITY` has it.
    assert!(!state.status_bar.is_visible(vrcx_0_gui_rune::statusbar::Segment::Uptime));
    state.status_bar.set(vrcx_0_gui_rune::statusbar::Segment::Uptime, true);
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("status-uptime").is_some());
    assert!(rt.find("status-zoom").is_some());
    assert!(rt.find("status-clocks-0").is_some());
    assert!(rt.find("status-clocks-1").is_some());
    assert!(rt.find("status-clocks-2").is_none());
    assert!(rt.find("status-vrchat").is_some());
    assert!(rt.find("status-now-playing").is_some());
    assert!(rt.find("status-instance-queue").is_some());
    assert!(rt.find("status-steamvr").is_some());
    // The connection dots are always there; the proxy is off.
    assert!(rt.find("status-servers").is_some());
    assert!(rt.find("status-ws").is_some());
    assert!(rt.find("status-proxy").is_none());
    // The session action buttons close the bar.
    assert!(rt.find("chatbox-toggle").is_some());
    assert!(rt.find("background-mode").is_some());

    // Hiding a segment removes it from the bar.
    rt.state.status_bar.set(vrcx_0_gui_rune::statusbar::Segment::Uptime, false);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("status-uptime").is_none());
    assert!(rt.find("status-clocks-0").is_some());
}

#[test]
fn the_sidebar_follows_a_stored_layout() {
    let stored = serde_json::json!([
        { "type": "item", "key": "game-log" },
        { "type": "item", "key": "tool-gallery" }
    ]);
    let mut state = State::default();
    state.apply_stored_nav(Some(&stored), false);
    let mut rt = runtime(state);
    rt.frame(0.0);
    // The stored order comes first, and the tool entry is now in the sidebar.
    assert!(rt.find("nav-game-log").is_some());
    assert!(rt.find("nav-tool-gallery").is_some());
    click(&mut rt, "nav-tool-gallery");
    assert_eq!(rt.state.route, Route::Gallery);
}

#[test]
fn the_theme_swatches_change_the_accent() {
    let mut rt = runtime(State { route: Route::Settings, ..State::default() });
    rt.frame(0.0);
    assert_eq!(rt.state.theme_color, "default");
    for key in ["blue", "green", "violet"] {
        assert!(rt.find(&format!("theme-swatch-{key}")).is_some(), "{key}");
    }
    click(&mut rt, "theme-swatch-blue");
    assert_eq!(rt.state.theme_color, "blue");
    // An unknown colour is refused.
    rt.state.set_theme_color("nonsense");
    assert_eq!(rt.state.theme_color, "blue");
}

#[test]
fn the_status_bar_toggles_hide_their_segment() {
    use vrcx_0_gui_rune::statusbar::Segment;
    let mut rt = runtime(State { route: Route::Settings, ..State::default() });
    rt.frame(0.0);
    assert!(rt.state.status_bar.is_visible(Segment::Servers));
    click(&mut rt, "status-toggle-servers");
    assert!(!rt.state.status_bar.is_visible(Segment::Servers));
    click(&mut rt, "status-toggle-servers");
    assert!(rt.state.status_bar.is_visible(Segment::Servers));
    // Every segment has a toggle.
    for segment in Segment::ALL {
        assert!(
            rt.find(&format!("status-toggle-{}", segment.key())).is_some(),
            "{segment:?}"
        );
    }
}

#[test]
fn the_moderation_page_draws_a_table() {
    let mut state = State { route: Route::Moderation, ..State::default() };
    state.moderation_rows = vec![vrcx_0_gui_rune::state::ModerationEntry {
        row: vrcx_0_gui_rune::moderation::Row {
            id: "mod_1".into(),
            moderation_type: "block".into(),
            source_display_name: "Ada".into(),
            target_display_name: "Bo".into(),
            source_user_id: "usr_a".into(),
            target_user_id: "usr_b".into(),
            created: "2024-03-05".into(),
        },
    }];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("moderation-table-header").is_some());
    assert!(rt.find("moderation-table-row-0").is_some());
    assert!(rt.find("moderation-table-head-created").is_some());
    assert!(rt.find(&format!("type_label_{}", "block")).is_none());
    // Without rows the table is the empty state, under its own key.
    let mut empty = runtime(State { route: Route::Moderation, ..State::default() });
    empty.frame(0.0);
    assert!(empty.find("moderation-table-empty").is_some());
    assert!(empty.find("moderation-table-row-0").is_none());
}

#[test]
fn zoom_shortcuts_change_the_zoom_segment() {
    let mut rt = runtime(State::default());
    rt.frame(0.0);
    assert_eq!(rt.state.zoom_level, 100);
    press(&mut rt, text_key("="), true, false, false);
    assert_eq!(rt.state.zoom_level, 105);
    assert!((rt.state.zoom - 1.05).abs() < f32::EPSILON);
    press(&mut rt, text_key("-"), true, false, false);
    assert_eq!(rt.state.zoom_level, 100);
    press(&mut rt, text_key("="), true, false, false);
    press(&mut rt, text_key("0"), true, false, false);
    assert_eq!(rt.state.zoom_level, 100);
    assert!((rt.state.zoom - 1.0).abs() < f32::EPSILON);
    assert!(rt.find("status-zoom").is_some());
}


