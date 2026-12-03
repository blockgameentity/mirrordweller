//! Headless checks on the pages and their tables.

use rune::{Env, Runtime};
use vrcx_0_gui_rune::{Route, State, view};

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

/// The feed paginates through `DataTablePagination`, one page at a time.
#[test]
fn the_feed_pager_steps_through_pages() {
    use vrcx_0_gui_rune::state::EntryRow;
    let mut rows = Vec::new();
    for index in 0..30 {
        rows.push(EntryRow {
            kind: String::new(),
            primary: format!("entry-{index}"),
            secondary: "s".into(),
            meta: format!("{index}"),
        });
    }
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_rows = rows;
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("feed-pagination").is_some());
    assert!(rt.find("feed-table-row-24").is_some());
    assert!(rt.find("feed-table-row-25").is_none());
    // The first page cannot step back.
    click(&mut rt, "feed-pagination-previous");
    assert_eq!(rt.state.feed_pagination.page_index, 0);
    click(&mut rt, "feed-pagination-next");
    assert_eq!(rt.state.feed_pagination.page_index, 1, "{:?}", rt.find("feed-pagination-next"));
    rt.frame(1.0 / 60.0);
    // The second page holds the last five rows, keyed from zero.
    assert!(rt.find("feed-table-row-0").is_some());
    assert!(rt.find("feed-table-row-5").is_none());
    // A bigger page size returns to the first page.
    click(&mut rt, "feed-pagination-page-size-value");
    assert_eq!(rt.state.feed_pagination.page_size, 50);
    assert_eq!(rt.state.feed_pagination.page_index, 0);
}

/// The columns view draws one pane per saved column, filtered by its types.
#[test]
fn the_feed_columns_view_draws_a_pane_per_column() {
    use vrcx_0_gui_rune::state::EntryRow;
    let row = |kind: &str, name: &str| EntryRow {
        primary: name.to_owned(),
        secondary: "s".to_owned(),
        meta: "now".to_owned(),
        kind: kind.to_owned(),
    };
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_rows = vec![row("GPS", "ada"), row("Online", "bob"), row("Bio", "cy")];
    state.feed_view_mode = "columns".to_owned();
    let mut rt = runtime(state);
    rt.frame(0.0);
    // The four preset columns each draw a title and a body.
    for column in ["fav", "location", "profile", "presence"] {
        assert!(rt.find(&format!("feed-column-{column}")).is_some(), "{column}");
        assert!(rt.find(&format!("feed-column-{column}-title")).is_some(), "{column}");
    }
    // `location` reads only GPS and `presence` only the online types.
    assert!(rt.find("feed-column-location-item-0").is_some());
    assert!(rt.find("feed-column-location-item-1").is_none());
    assert!(rt.find("feed-column-presence-item-0").is_some());
    assert!(rt.find("feed-column-presence-item-1").is_none());
    // The table is gone while the columns are shown.
    assert!(rt.find("feed-table").is_none());
    assert!(rt.find("feed-columns-scroll").is_some());
}

/// The expanded row hangs under the feed table when a record is open.
#[test]
fn the_feed_draws_the_expanded_row_of_an_open_record() {
    use vrcx_0_gui_rune::feedexpanded::Expanded;
    use vrcx_0_gui_rune::state::EntryRow;
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_rows = vec![EntryRow {
        primary: "ada".into(),
        secondary: "GPS".into(),
        meta: "now".into(),
        kind: "GPS".into(),
    }];
    let mut rt = runtime(state);
    rt.frame(0.0);
    // No record is open, so there is no expanded row.
    assert!(rt.find("feed-expanded").is_none());
    // Opening a `GPS` record shows both places and the arrow between them.
    rt.state.feed_expanded = Some(Expanded {
        kind: "GPS".to_owned(),
        previous_location: "wrld_a:1".to_owned(),
        stayed_ms: 60_000,
        location: "wrld_b:2".to_owned(),
        world_name: "Beta".to_owned(),
        group_name: "Group".to_owned(),
        ..Expanded::default()
    });
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("feed-expanded").is_some());
    assert!(rt.find("feed-expanded-gps").is_some());
    assert!(rt.find("feed-expanded-previous-location").is_some());
    assert!(rt.find("feed-expanded-current-location").is_some());
}

/// `FeedTableShell`'s empty body reports why there is nothing to show.
#[test]
fn the_feed_empty_body_reports_its_load_status() {
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_welcome_seen = true;
    state.feed_load_status = "running".to_owned();
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("feed-empty-spinner").is_some());
    // A failed query says so instead of offering the empty state.
    rt.state.feed_load_status = "error".to_owned();
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("feed-empty-spinner").is_none());
    assert!(rt.find("feed-empty-message").is_some());
    // Favorites-only with favorites still hydrating outranks the idle state.
    rt.state.feed_load_status = "idle".to_owned();
    rt.state.feed_favorites_only = true;
    rt.state.feed_favorites_loaded = false;
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("feed-empty-message").is_some());
}

/// The footer under the table counts the rows and notes the favorites filter.
#[test]
fn the_feed_footer_counts_the_rows() {
    use vrcx_0_gui_rune::state::EntryRow;
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_rows = vec![
        EntryRow { kind: "GPS".into(), primary: "ada".into(), secondary: "s".into(), meta: "1".into() },
        EntryRow { kind: "GPS".into(), primary: "bob".into(), secondary: "s".into(), meta: "2".into() },
    ];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("feed-footer").is_some());
    assert!(rt.find("feed-row-count").is_some());
    // The favorites-only note joins the same label.
    rt.state.feed_favorites_only = true;
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("feed-row-count").is_some());
}

/// Pressing a feed row opens its diff, and pressing it again closes it.
#[test]
fn a_feed_row_press_expands_and_collapses_its_diff() {
    use vrcx_0_gui_rune::feedexpanded::Expanded;
    use vrcx_0_gui_rune::state::EntryRow;
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_rows = vec![EntryRow {
        primary: "ada".into(),
        secondary: "GPS".into(),
        meta: "now".into(),
        kind: "GPS".into(),
    }];
    state.feed_diffs = vec![(
        0,
        Expanded {
            kind: "GPS".to_owned(),
            previous_location: "wrld_a:1".to_owned(),
            location: "wrld_b:2".to_owned(),
            ..Expanded::default()
        },
    )];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("feed-expanded").is_none());
    click(&mut rt, "feed-table-row-0");
    assert_eq!(rt.state.feed_expanded_index, Some(0));
    assert!(rt.state.feed_expanded.is_some());
    rt.frame(1.0 / 60.0);
    assert!(rt.find("feed-expanded-gps").is_some());
    // The same press again closes it.
    click(&mut rt, "feed-table-row-0");
    assert_eq!(rt.state.feed_expanded_index, None);
    assert!(rt.state.feed_expanded.is_none());
}

/// The feed's search box scopes the feed to the friends it is given.
#[test]
fn the_feed_search_box_shows_chips_and_candidates() {
    use vrcx_0_gui_rune::feedsearch::{Candidate, candidates};
    use vrcx_0_gui_rune::state::FriendRow;
    let mut state = State { route: Route::Feed, ..State::default() };
    state.friends = vec![
        FriendRow { id: "usr_a".into(), display_name: "Ada".into(), status: "active".into(), ..FriendRow::default() },
        FriendRow { id: "usr_b".into(), display_name: "Bob".into(), status: "active".into(), ..FriendRow::default() },
    ];
    state.feed_scope = vec!["usr_a".into()];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("feed-search-box").is_some());
    assert!(rt.find("feed-search-field").is_some());
    assert!(rt.find("feed-search-chip-usr_a").is_some());
    // The clear button only exists while there is something to clear.
    assert!(rt.find("feed-search-clear").is_some());
    // The roster the page hands the box, and the list it builds from it.
    let roster: Vec<Candidate> = rt
        .state
        .friends
        .iter()
        .map(|friend| Candidate {
            user_id: friend.id.clone(),
            display_name: friend.display_name.clone(),
        })
        .collect();
    assert_eq!(
        candidates(&roster, &rt.state.feed_scope, ""),
        vec!["usr_a".to_owned(), "usr_b".to_owned()]
    );
}

/// The feed's headers sort on the columns `useFeedColumns` declares.
#[test]
fn a_feed_table_sorts_on_its_header() {
    use vrcx_0_gui_rune::state::EntryRow;
    let mut rt = runtime(State {
        feed_rows: vec![
            EntryRow { kind: "GPS".into(), primary: "ada".into(), secondary: "a".into(), meta: "2".into() },
            EntryRow { kind: "Bio".into(), primary: "bob".into(), secondary: "b".into(), meta: "1".into() },
        ],
        ..State::default()
    });
    rt.frame(0.0);
    // Every sortable column carries its sort glyph; the expander and the detail
    // column do not.
    assert!(rt.find("feed-table-head-sort-created_at").is_some());
    assert!(rt.find("feed-table-head-sort-displayName").is_some());
    assert!(rt.find("feed-table-head-sort-type").is_some());
    assert!(rt.find("feed-table-head-sort-detail").is_none());
    // A sortable column prefers descending first, then ascending, then clears.
    click(&mut rt, "feed-table-head-created_at");
    assert_eq!(rt.state.feed_sorted_column.as_deref(), Some("created_at"));
    assert!(rt.state.feed_sorted_descending);
    click(&mut rt, "feed-table-head-created_at");
    assert!(!rt.state.feed_sorted_descending);
    click(&mut rt, "feed-table-head-created_at");
    assert!(rt.state.feed_sorted_column.is_none());
}

/// Every page renders real rows from state, not a placeholder.
#[test]
fn pages_render_the_data_they_are_given() {
    use vrcx_0_gui_rune::state::{
        AvatarRow, EntryRow, FavoriteRow, FriendRow, GroupRow, NotificationRow, SessionRow,
    };

    // Friends: sorted by the ported status rank, with a dot each.
    let mut state = State { route: Route::FriendLocations, ..State::default() };
    state.friends = vec![
        FriendRow { id: "off".into(), display_name: "Offline Guy".into(), status: "offline".into(), ..FriendRow::default() },
        FriendRow { id: "on".into(), display_name: "Online Guy".into(), status: "active".into(), ..FriendRow::default() },
        FriendRow { id: "join".into(), display_name: "Join Me Guy".into(), status: "joinme".into(), ..FriendRow::default() },
    ];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("friend-on").is_some());
    assert!(rt.find("friend-join").is_some());
    assert!(rt.find("friend-dot-on").is_some());
    assert!(rt.find("friends-toolbar").is_some());

    // Feed.
    let mut state = State { route: Route::Feed, ..State::default() };
    state.feed_rows = vec![EntryRow { kind: String::new(), primary: "Ada".into(), secondary: "jumped in".into(), meta: "a minute ago".into() }];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("feed-table-header").is_some());
    assert!(rt.find("feed-table-row-0").is_some());

    // Game log builds the duration summary from its own rows.
    let mut state = State { route: Route::GameLog, ..State::default() };
    state.game_log_rows = vec![
        SessionRow { primary: "Ada".into(), secondary: "wrld_1".into(), meta: "x".into(), minutes: 90 },
        SessionRow { primary: "Ada".into(), secondary: "wrld_2".into(), meta: "y".into(), minutes: 30 },
    ];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("game-log-duration-name:ADA").is_some());
    assert!(rt.find("game-log-table-row-1").is_some());

    // Favorites go through the sort chain.
    let mut state = State { route: Route::FavoriteWorlds, ..State::default() };
    state.favorite_rows = vec![
        FavoriteRow { id: "w1".into(), title: "Zeta".into(), kind: vrcx_0_gui_rune::favorites::Kind::World, player_count: Some(2), ..FavoriteRow::default() },
        FavoriteRow { id: "w2".into(), title: "Alpha".into(), kind: vrcx_0_gui_rune::favorites::Kind::World, player_count: Some(9), ..FavoriteRow::default() },
    ];
    state.favorite_sort = "players".into();
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("favorite-w2").is_some());
    assert!(rt.find("favorites-toolbar").is_some());

    // Groups honour their stored order.
    let mut state = State { route: Route::MyGroups, ..State::default() };
    state.group_rows = vec![
        GroupRow { id: "g1".into(), display_name: "One".into(), members: 10 },
        GroupRow { id: "g2".into(), display_name: "Two".into(), members: 20 },
    ];
    state.group_order = vec!["g2".into(), "g1".into()];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("group-g2").is_some());

    // Notifications bucket by lifecycle.
    let mut state = State { route: Route::Notification, ..State::default() };
    state.notification_rows = vec![
        NotificationRow { title: "Invite".into(), kind: "invite".into(), at: "2024-03-05T10:00:00Z".into(), unseen: true },
        NotificationRow { title: "Message".into(), kind: "message".into(), at: "2024-03-05T09:00:00Z".into(), unseen: false },
    ];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("notification-group-action").is_some());
    assert!(rt.find("notification-group-activity").is_some());
    assert!(rt.find("notification-0").is_some());

    // Avatars read their platform packages.
    let mut state = State { route: Route::MyAvatars, ..State::default() };
    state.avatar_rows = vec![AvatarRow {
        id: "avtr_1".into(),
        name: "Fox".into(),
        current: true,
        unity_packages: Some(serde_json::json!([{ "platform": "standalonewindows" }])),
    }];
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("avatar-avtr_1").is_some());

    // The activity heatmap draws 24 bars.
    let mut state = State { route: Route::Activity, ..State::default() };
    let mut hours = vec![0i64; vrcx_0_gui_rune::activity::hours_len()];
    hours[2 * 24 + 20] = 5;
    state.activity_hours = hours;
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("activity-hour-20").is_some());
    assert!(rt.find("activity-summary").is_some());

    // The tools index links every tool.
    let rt = {
        let mut r = runtime(State { route: Route::Tools, ..State::default() });
        r.frame(0.0);
        r
    };
    assert!(rt.find("tool-gallery").is_some());
    assert!(rt.find("tool-chatbox").is_some());

    // Inventory shows the categories and the initial tab.
    let mut rt = runtime(State { route: Route::Inventory, ..State::default() });
    rt.frame(0.0);
    assert!(rt.find("inventory-category-emojis").is_some());
    assert!(rt.find("inventory-category-cosmetics").is_some());
    assert!(rt.find("inventory-tab-custom").is_some());
}
