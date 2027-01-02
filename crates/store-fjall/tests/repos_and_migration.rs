//! End-to-end tests for all typed Fjall repositories, rollups, archive
//! backup/restore, and the schema-aware SQLite -> Fjall migrator.

use serde_json::json;
use tempfile::TempDir;
use vrcx_0_store_fjall::keys::parse_iso_to_ms;
use vrcx_0_store_fjall::repos::*;
use vrcx_0_store_fjall::{FjallStore, Partition};

fn open_store() -> (TempDir, FjallStore) {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = FjallStore::open(dir.path().join("fjall")).expect("open fjall");
    (dir, store)
}

#[test]
fn config_cookies_secrets_memos_and_moderation() {
    let (_dir, store) = open_store();

    // Config
    let cfg = ConfigRepo::new(&store);
    assert_eq!(cfg.write_generation(), 0);
    assert_eq!(cfg.set_string("theme", "dark").unwrap(), 1);
    assert_eq!(cfg.set_bool("autoStart", true).unwrap(), 2);
    assert_eq!(cfg.set_i64("limit", 42).unwrap(), 3);
    assert_eq!(cfg.set_json("list", &json!([1, 2, 3])).unwrap(), 4);
    assert_eq!(cfg.set_string("ui.font", "inter").unwrap(), 5);
    assert_eq!(cfg.get_string("theme", "light").unwrap(), "dark");
    assert!(cfg.get_bool("autoStart", false).unwrap());
    assert_eq!(cfg.get_i64("limit", 0).unwrap(), 42);
    assert_eq!(cfg.get_json("list", json!([])).unwrap(), json!([1, 2, 3]));
    assert_eq!(cfg.prefix("ui.").unwrap().len(), 1);
    assert_eq!(cfg.list().unwrap().len(), 5);
    cfg.delete("ui.font").unwrap();
    assert!(cfg.prefix("ui.").unwrap().is_empty());
    assert_eq!(cfg.write_generation(), 6);

    // Cookies
    let cookies = CookiesRepo::new(&store);
    cookies.set_default("auth=abc; twoFactorAuth=xyz").unwrap();
    assert_eq!(
        cookies.get_default().unwrap().as_deref(),
        Some("auth=abc; twoFactorAuth=xyz")
    );
    assert_eq!(cookies.list().unwrap().len(), 1);

    // Secrets
    let secrets = SecretsRepo::new(&store);
    secrets
        .put(&SecretRecord {
            key: "api_key".into(),
            payload: "enc1:opaque".into(),
            encrypted: true,
            updated_at: "2026-03-01T00:00:00.000Z".into(),
        })
        .unwrap();
    assert!(secrets.get("api_key").unwrap().unwrap().encrypted);

    // Memos & Notes
    let memos = MemosRepo::new(&store);
    memos
        .save_user_memo(&MemoRecord {
            id: "usr_a".into(),
            edited_at: "2026-03-01T01:00:00.000Z".into(),
            memo: "Met in Black Cat".into(),
        })
        .unwrap();
    memos
        .save_world_memo(&MemoRecord {
            id: "wrld_1".into(),
            edited_at: "2026-03-01T02:00:00.000Z".into(),
            memo: "Chill vibe".into(),
        })
        .unwrap();
    memos
        .save_avatar_memo(&MemoRecord {
            id: "avtr_1".into(),
            edited_at: "2026-03-01T03:00:00.000Z".into(),
            memo: "Favorite shader".into(),
        })
        .unwrap();
    memos
        .save_user_note(
            "usr_me",
            &UserNoteRecord {
                user_id: "usr_a".into(),
                display_name: "Alice".into(),
                note: "Likes jazz".into(),
                created_at: "2026-03-01T04:00:00.000Z".into(),
            },
        )
        .unwrap();
    assert_eq!(memos.count_user_memos().unwrap(), 1);
    assert_eq!(
        memos.get_world_memo("wrld_1").unwrap().unwrap().memo,
        "Chill vibe"
    );
    assert_eq!(
        memos.get_avatar_memo("avtr_1").unwrap().unwrap().memo,
        "Favorite shader"
    );
    assert_eq!(
        memos
            .get_user_note("usr_me", "usr_a")
            .unwrap()
            .unwrap()
            .note,
        "Likes jazz"
    );

    // Local moderation
    let mods = LocalModerationRepo::new(&store);
    mods.set(
        "usr_me",
        &LocalModerationRecord {
            user_id: "usr_loud".into(),
            updated_at: "2026-03-01T05:00:00.000Z".into(),
            display_name: "LoudGuy".into(),
            block: false,
            mute: true,
        },
    )
    .unwrap();
    let got = mods.get("usr_me", "usr_loud").unwrap().unwrap();
    assert!(got.mute && !got.block);
    assert_eq!(mods.list("usr_me").unwrap().len(), 1);
}

#[test]
fn cache_entities_favorites_and_screenshots() {
    let (_dir, store) = open_store();

    // Worlds
    let worlds = WorldsRepo::new(&store);
    worlds
        .upsert(&CacheEntityRecord {
            id: "wrld_home".into(),
            name: "Cozy Cabin".into(),
            author_name: "Builder".into(),
            ..CacheEntityRecord::default()
        })
        .unwrap();
    assert_eq!(worlds.search("cabin", 10).unwrap().len(), 1);

    // Avatars + history + wear log + tags
    let avatars = AvatarsRepo::new(&store);
    avatars
        .upsert(&CacheEntityRecord {
            id: "avtr_1".into(),
            name: "Fox".into(),
            ..CacheEntityRecord::default()
        })
        .unwrap();
    avatars
        .upsert_history(
            "usr_me",
            &AvatarHistoryRecord {
                avatar_id: "avtr_1".into(),
                created_at: "2026-03-01T10:00:00.000Z".into(),
                time_ms: 120_000,
            },
        )
        .unwrap();
    avatars
        .append_wear_log(
            "usr_me",
            AvatarWearLogRecord {
                avatar_id: "avtr_1".into(),
                started_at: "2026-03-01T09:00:00.000Z".into(),
                ended_at: "2026-03-01T10:00:00.000Z".into(),
                time_ms: 3_600_000,
                ..AvatarWearLogRecord::default()
            },
        )
        .unwrap();
    avatars
        .set_tag(&AvatarTagRecord {
            avatar_id: "avtr_1".into(),
            tag: "comfy".into(),
            color: Some("#ff8800".into()),
        })
        .unwrap();
    assert_eq!(avatars.distinct_tags().unwrap(), vec!["comfy"]);
    assert_eq!(avatars.list_wear_log("usr_me", 10).unwrap().len(), 1);

    // Browse history
    let bh = BrowseHistoryRepo::new(&store);
    let rec1 = bh
        .record(BrowseHistoryRecord {
            owner_user_id: "usr_me".into(),
            entity_kind: BrowseHistoryKind::World,
            entity_id: "wrld_home".into(),
            title: "Cozy Cabin".into(),
            image_url: String::new(),
            first_viewed_at: "2026-03-01T08:00:00.000Z".into(),
            last_viewed_at: "2026-03-01T08:00:00.000Z".into(),
            last_viewed_at_ms: 0,
            view_count: 1,
        })
        .unwrap();
    let rec2 = bh
        .record(BrowseHistoryRecord {
            last_viewed_at: "2026-03-01T09:00:00.000Z".into(),
            ..rec1
        })
        .unwrap();
    assert_eq!(rec2.view_count, 2);
    assert_eq!(rec2.first_viewed_at, "2026-03-01T08:00:00.000Z");

    // Mutual graph
    let mg = MutualGraphRepo::new(&store);
    mg.replace_friend_links(
        "usr_me",
        "usr_a",
        &["usr_b".into(), "usr_c".into()],
        &MutualGraphMetaRecord {
            friend_id: "usr_a".into(),
            last_fetched_at: "2026-03-01T10:00:00.000Z".into(),
            opted_out: false,
            total_count: Some(2),
        },
    )
    .unwrap();
    let snap = mg.snapshot("usr_me").unwrap();
    assert_eq!(snap.friends, vec!["usr_a"]);
    assert_eq!(snap.links["usr_a"], vec!["usr_b", "usr_c"]);

    // Profile bio
    let bios = ProfileBioRepo::new(&store);
    bios.upsert(
        "usr_me",
        &ProfileBioRecord {
            user_id: "usr_a".into(),
            bio: "Hello VR".into(),
            bio_links: Vec::new(),
            checked_at: "2026-03-01T10:00:00.000Z".into(),
        },
    )
    .unwrap();
    assert_eq!(
        bios.next_stale_friend("usr_me", &["usr_a".into(), "usr_b".into()])
            .unwrap()
            .as_deref(),
        Some("usr_b")
    );

    // Favorites + saved group collections
    let favs = FavoritesRepo::new(&store);
    let grp = favs
        .create_group(
            "usr_me",
            FavoriteKind::World,
            "Hangouts",
            "2026-03-01T10:00:00.000Z",
        )
        .unwrap();
    favs.add_item(grp.id, "wrld_home", "2026-03-01T10:01:00.000Z")
        .unwrap();
    assert_eq!(favs.list_items(grp.id).unwrap().len(), 1);
    favs.upsert_saved_group_collection(&SavedGroupCollectionRecord {
        id: "col_1".into(),
        owner_scope: "usr_me".into(),
        name: "Music".into(),
        group_ids: vec!["grp_1".into()],
        created_at: "2026-03-01T10:00:00.000Z".into(),
    })
    .unwrap();
    favs.add_group_to_collection("usr_me", "col_1", "grp_2")
        .unwrap();
    assert_eq!(
        favs.list_saved_group_collections("usr_me").unwrap()[0].group_ids,
        vec!["grp_1", "grp_2"]
    );

    // Screenshots & filter query
    let sc = ScreenshotCacheRepo::new(&store);
    sc.upsert_files(&[
        ScreenshotFileRecord {
            path: "/pics/a.png".into(),
            scan_root: "/pics".into(),
            folder_path: "/pics".into(),
            file_name: "a.png".into(),
            world_id: Some("wrld_home".into()),
            world_name: Some("Cozy Cabin".into()),
            captured_at_ms: 2_000,
            metadata_json: Some(
                json!({"players": [{"id": "usr_a", "displayName": "Alice"}, {"id": "usr_b", "displayName": "Bob"}]})
                    .to_string(),
            ),
            ..ScreenshotFileRecord::default()
        },
        ScreenshotFileRecord {
            path: "/pics/b.png".into(),
            scan_root: "/pics".into(),
            folder_path: "/pics".into(),
            file_name: "b.png".into(),
            world_id: Some("wrld_other".into()),
            world_name: Some("Neon Club".into()),
            captured_at_ms: 3_000,
            metadata_json: Some(
                json!({"players": [{"id": "usr_a", "displayName": "Alice"}]}).to_string(),
            ),
            ..ScreenshotFileRecord::default()
        },
    ])
    .unwrap();

    let both = sc
        .query_filtered(
            "/pics",
            &ScreenshotFilter {
                people: vec!["usr_a".into(), "usr_b".into()],
                people_match: ScreenshotPeopleMatch::All,
                ..ScreenshotFilter::default()
            },
            None,
        )
        .unwrap();
    assert_eq!(both.len(), 1);
    assert_eq!(both[0].file_name, "a.png");

    let by_text = sc
        .query_filtered(
            "/pics",
            &ScreenshotFilter {
                text: "neon".into(),
                ..ScreenshotFilter::default()
            },
            None,
        )
        .unwrap();
    assert_eq!(by_text.len(), 1);
    assert_eq!(by_text[0].file_name, "b.png");

    // Screenshot favorites
    let sfav = ScreenshotFavoritesRepo::new(&store);
    sfav.upsert(&ScreenshotFavoriteRecord {
        path: "/pics/a.png".into(),
        size_bytes: 1234,
        sha256: "deadbeef".into(),
        created_at: "2026-03-01T10:00:00.000Z".into(),
    })
    .unwrap();
    assert_eq!(sfav.list().unwrap().len(), 1);
}

#[test]
fn feed_notifications_gamelog_and_social_aggregates() {
    let (_dir, store) = open_store();
    let owner = "usr_me";

    let friends = FriendsRepo::new(&store);
    friends
        .replace_current(
            owner,
            &[
                FriendCurrentRecord {
                    user_id: "usr_a".into(),
                    display_name: "Alice".into(),
                    trust_level: "Trusted".into(),
                    friend_number: 1,
                },
                FriendCurrentRecord {
                    user_id: "usr_b".into(),
                    display_name: "Bob".into(),
                    trust_level: "Known".into(),
                    friend_number: 2,
                },
            ],
        )
        .unwrap();

    // Feed pagination & world friend visits
    let feed = FeedRepo::new(&store);
    let mut batch = vec![
        FeedRecord {
            kind: Some(FeedKind::Gps),
            created_at: "2026-03-01T10:00:00.000Z".into(),
            user_id: "usr_a".into(),
            display_name: "Alice".into(),
            location: "wrld_club:111~friends(usr_a)".into(),
            world_name: "Club".into(),
            ..FeedRecord::default()
        },
        FeedRecord {
            kind: Some(FeedKind::OnlineOffline),
            created_at: "2026-03-02T10:00:00.000Z".into(),
            user_id: "usr_b".into(),
            display_name: "Bob".into(),
            event_type: "Online".into(),
            location: "wrld_club:222".into(),
            world_name: "Club".into(),
            ..FeedRecord::default()
        },
        FeedRecord {
            kind: Some(FeedKind::Status),
            created_at: "2026-03-03T10:00:00.000Z".into(),
            user_id: "usr_a".into(),
            display_name: "Alice".into(),
            status: "join me".into(),
            status_description: "chilling".into(),
            ..FeedRecord::default()
        },
        // Non-friend visit must not count toward friend visits.
        FeedRecord {
            kind: Some(FeedKind::Gps),
            created_at: "2026-03-03T11:00:00.000Z".into(),
            user_id: "usr_stranger".into(),
            display_name: "Stranger".into(),
            location: "wrld_club:333".into(),
            ..FeedRecord::default()
        },
    ];
    feed.batch_append(owner, &mut batch).unwrap();

    let page1 = feed
        .query(
            owner,
            &FeedQuery {
                limit: 2,
                ..FeedQuery::default()
            },
        )
        .unwrap();
    assert_eq!(page1.items.len(), 2);
    assert!(page1.next_cursor.is_some());
    assert!(page1.items[0].created_at_ms >= page1.items[1].created_at_ms);

    let page2 = feed
        .query(
            owner,
            &FeedQuery {
                cursor: page1.next_cursor,
                limit: 2,
                ..FeedQuery::default()
            },
        )
        .unwrap();
    assert_eq!(page2.items.len(), 2);
    assert!(page2.next_cursor.is_none());

    // Notifications upsert, unseen count, mark_seen, search
    let notifs = NotificationsRepo::new(&store);
    notifs
        .upsert(
            owner,
            NotificationRecord {
                id: "not_1".into(),
                version: Some(NotificationVersion::V2),
                created_at: "2026-03-03T12:00:00.000Z".into(),
                notification_type: "invite".into(),
                sender_user_id: "usr_a".into(),
                sender_username: "Alice".into(),
                message: "Come hang out!".into(),
                seen: false,
                ..NotificationRecord::default()
            },
        )
        .unwrap();
    assert_eq!(notifs.count_unseen(owner).unwrap(), 1);
    assert_eq!(
        notifs
            .query(
                owner,
                &NotificationQuery {
                    types: vec!["invite".into()],
                    unseen_only: true,
                    search: "hang out".into(),
                    limit: 10,
                    ..NotificationQuery::default()
                },
            )
            .unwrap()
            .len(),
        1
    );
    notifs.mark_seen(owner, "not_1", true).unwrap();
    assert_eq!(notifs.count_unseen(owner).unwrap(), 0);

    // GameLog + instance history + copresence + fading friends
    let gl = GameLogRepo::new(&store);
    let mut gl_batch = vec![
        GameLogRecord {
            kind: Some(GameLogKind::Location),
            created_at: "2026-02-10T10:00:00.000Z".into(),
            location: "wrld_club:100~friends(usr_me)".into(),
            world_name: "Club".into(),
            ..GameLogRecord::default()
        },
        // Alice spent 90 minutes prior, 10 minutes recent -> fading friend!
        GameLogRecord {
            kind: Some(GameLogKind::JoinLeave),
            created_at: "2026-02-10T11:30:00.000Z".into(),
            event_type: "OnPlayerLeft".into(),
            location: "wrld_club:100~friends(usr_me)".into(),
            user_id: "usr_a".into(),
            display_name: "Alice".into(),
            time_ms: 90 * 60_000,
            ..GameLogRecord::default()
        },
        GameLogRecord {
            kind: Some(GameLogKind::JoinLeave),
            created_at: "2026-03-02T12:10:00.000Z".into(),
            event_type: "OnPlayerLeft".into(),
            location: "wrld_club:100~friends(usr_me)".into(),
            user_id: "usr_a".into(),
            display_name: "Alice".into(),
            time_ms: 10 * 60_000,
            ..GameLogRecord::default()
        },
        GameLogRecord {
            kind: Some(GameLogKind::JoinLeave),
            created_at: "2026-03-02T12:20:00.000Z".into(),
            event_type: "OnPlayerLeft".into(),
            location: "wrld_club:100~friends(usr_me)".into(),
            user_id: "usr_stranger".into(),
            display_name: "Stranger".into(),
            time_ms: 20 * 60_000,
            ..GameLogRecord::default()
        },
    ];
    gl.batch_append(owner, &mut gl_batch).unwrap();

    let hist = gl
        .previous_instance_history(owner, "usr_a", None, None, 10)
        .unwrap();
    assert_eq!(hist.len(), 2);
    assert_eq!(hist[0].world_name, "Club");

    let activity = ActivityRepo::new(&store);
    assert_eq!(activity.count_leave_rollups(owner).unwrap(), 3);

    // Copresence (friends only)
    let cop = activity
        .copresence_summary(&CopresenceSummaryQuery {
            owner_user_id: owner.into(),
            audience: CopresenceAudience::Friends,
            group_by: CopresenceGroupBy::FriendWorld,
            ..CopresenceSummaryQuery::default()
        })
        .unwrap();
    assert_eq!(cop.rows.len(), 1);
    assert_eq!(cop.rows[0].user_id, "usr_a");
    assert_eq!(cop.rows[0].total_minutes, 100);
    assert_eq!(cop.rows[0].world_name, "Club");
    assert_eq!(cop.rows[0].dominant_access_bucket, "friends");

    // Fading friends
    let fading = activity
        .fading_friends(&FadingFriendsQuery {
            owner_user_id: owner.into(),
            prior_from_ms: parse_iso_to_ms("2026-02-01T00:00:00.000Z"),
            pivot_ms: parse_iso_to_ms("2026-02-20T00:00:00.000Z"),
            now_ms: parse_iso_to_ms("2026-03-10T00:00:00.000Z"),
            min_prior_minutes: 30,
            limit: Some(10),
        })
        .unwrap();
    assert_eq!(fading.len(), 1);
    assert_eq!(fading[0].user_id, "usr_a");
    assert_eq!(fading[0].prior_minutes, 90);
    assert_eq!(fading[0].recent_minutes, 10);
    assert_eq!(fading[0].drop_percent, 88);

    // World friend visits + recent counts
    let wfv = activity.world_friend_visits(owner, "wrld_club").unwrap();
    assert_eq!(wfv.friend_count, 2);
    assert_eq!(wfv.friends[0].user_id, "usr_b");

    let recent = activity
        .world_recent_friend_counts(owner, &["wrld_club".into()], "2026-03-02T00:00:00.000Z")
        .unwrap();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].friend_count, 1);

    // Rebuild rollups produces exact same count
    let rebuilt = activity.rebuild_copresence_rollups(owner).unwrap();
    assert_eq!(rebuilt, 3);

    // Unified timeline combines feed + game log
    let timeline = activity.unified_timeline(owner, None, None, 20).unwrap();
    assert_eq!(timeline.len(), 8);
    assert!(timeline
        .windows(2)
        .all(|w| w[0].created_at_ms >= w[1].created_at_ms));
}

#[cfg(feature = "sqlite-migrator")]
#[test]
fn end_to_end_vrcx0_sqlite_migration_populates_typed_repos() {
    use rusqlite::Connection;
    use vrcx_0_store_fjall::SqliteImporter;

    let dir = tempfile::tempdir().expect("tempdir");
    let sqlite_path = dir.path().join("VRCX-0.sqlite3");
    let conn = Connection::open(&sqlite_path).expect("create sqlite");
    conn.execute_batch(
        "CREATE TABLE owners (id INTEGER PRIMARY KEY AUTOINCREMENT, user_id TEXT NOT NULL UNIQUE);
         INSERT INTO owners (user_id) VALUES ('usr_me-01');

         CREATE TABLE configs (key TEXT PRIMARY KEY, value TEXT);
         INSERT INTO configs VALUES ('themeMode', 'dark'), ('maxItems', '100');

         CREATE TABLE cookies (key TEXT PRIMARY KEY, value TEXT);
         INSERT INTO cookies VALUES ('default', 'auth=secret');

         CREATE TABLE cache_world (id TEXT PRIMARY KEY, added_at TEXT, author_id TEXT, author_name TEXT, created_at TEXT, description TEXT, image_url TEXT, name TEXT, release_status TEXT, thumbnail_image_url TEXT, updated_at TEXT, version INTEGER);
         INSERT INTO cache_world VALUES ('wrld_abc', '2026-01-01', 'usr_dev', 'Dev', '2025-01-01', 'Great world', '', 'Dreamscape', 'public', '', '2026-01-01', 3);

         CREATE TABLE cache_avatar (id TEXT PRIMARY KEY, added_at TEXT, author_id TEXT, author_name TEXT, created_at TEXT, description TEXT, image_url TEXT, name TEXT, release_status TEXT, thumbnail_image_url TEXT, updated_at TEXT, version INTEGER);
         INSERT INTO cache_avatar VALUES ('avtr_xyz', '2026-01-01', 'usr_dev', 'Dev', '2025-01-01', 'Cute', '', 'Kitsune', 'public', '', '2026-01-01', 2);

         CREATE TABLE avatar_tags (avatar_id TEXT NOT NULL, tag TEXT NOT NULL, color TEXT, PRIMARY KEY (avatar_id, tag));
         INSERT INTO avatar_tags VALUES ('avtr_xyz', 'main', '#00ffaa');

         CREATE TABLE memos (user_id TEXT PRIMARY KEY, edited_at TEXT, memo TEXT);
         INSERT INTO memos VALUES ('usr_f1', '2026-02-01T00:00:00.000Z', 'Bestie');

         CREATE TABLE world_memos (world_id TEXT PRIMARY KEY, edited_at TEXT, memo TEXT);
         INSERT INTO world_memos VALUES ('wrld_abc', '2026-02-01T00:00:00.000Z', 'Quiet spot');

         CREATE TABLE vrcx0_favorite_group (id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, owner_id INTEGER NOT NULL DEFAULT 0, name TEXT NOT NULL, sort_order INTEGER NOT NULL, created_at TEXT NOT NULL);
         INSERT INTO vrcx0_favorite_group VALUES (1, 'world', 1, 'Chill', 0, '2026-02-01T00:00:00.000Z');

         CREATE TABLE vrcx0_favorite_item (id INTEGER PRIMARY KEY AUTOINCREMENT, group_id INTEGER NOT NULL, entity_id TEXT NOT NULL, sort_order INTEGER, created_at TEXT NOT NULL);
         INSERT INTO vrcx0_favorite_item VALUES (10, 1, 'wrld_abc', 0, '2026-02-01T00:01:00.000Z');

         CREATE TABLE browse_history (owner_user_id TEXT NOT NULL, entity_kind TEXT NOT NULL, entity_id TEXT NOT NULL, title TEXT NOT NULL, image_url TEXT NOT NULL, first_viewed_at TEXT NOT NULL, last_viewed_at TEXT NOT NULL, view_count INTEGER NOT NULL, PRIMARY KEY (owner_user_id, entity_kind, entity_id));
         INSERT INTO browse_history VALUES ('usr_me-01', 'world', 'wrld_abc', 'Dreamscape', '', '2026-02-01T00:00:00.000Z', '2026-02-02T00:00:00.000Z', 4);

         CREATE TABLE favorite_screenshot (id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE, size_bytes INTEGER NOT NULL, sha256 TEXT NOT NULL, created_at TEXT NOT NULL);
         INSERT INTO favorite_screenshot (path, size_bytes, sha256, created_at) VALUES ('/shots/1.png', 2048, 'abcd', '2026-02-03T00:00:00.000Z');

         CREATE TABLE gamelog_location (id INTEGER PRIMARY KEY, created_at TEXT, location TEXT, world_id TEXT, world_name TEXT, time INTEGER, group_name TEXT, owner_id INTEGER);
         INSERT INTO gamelog_location VALUES (1, '2026-03-01T20:00:00.000Z', 'wrld_abc:999~friends(usr_me-01)', 'wrld_abc', 'Dreamscape', 0, '', 1);

         CREATE TABLE gamelog_join_leave (id INTEGER PRIMARY KEY, created_at TEXT, type TEXT, display_name TEXT, location TEXT, user_id TEXT, time INTEGER, owner_id INTEGER);
         INSERT INTO gamelog_join_leave VALUES (1, '2026-03-01T20:45:00.000Z', 'OnPlayerLeft', 'Fren1', 'wrld_abc:999~friends(usr_me-01)', 'usr_f1', 2700000, 1);

         CREATE TABLE usrme01_friend_log_current (user_id TEXT PRIMARY KEY, display_name TEXT, trust_level TEXT, friend_number INTEGER);
         INSERT INTO usrme01_friend_log_current VALUES ('usr_f1', 'Fren1', 'Trusted', 1);

         CREATE TABLE usrme01_feed_gps (id INTEGER PRIMARY KEY, created_at TEXT, user_id TEXT, display_name TEXT, location TEXT, world_name TEXT, previous_location TEXT, time INTEGER, group_name TEXT);
         INSERT INTO usrme01_feed_gps VALUES (1, '2026-03-01T20:05:00.000Z', 'usr_f1', 'Fren1', 'wrld_abc:999~friends(usr_me-01)', 'Dreamscape', '', 0, '');

         CREATE TABLE usrme01_notifications_v2 (id TEXT PRIMARY KEY, created_at TEXT, updated_at TEXT, expires_at TEXT, type TEXT, link TEXT, link_text TEXT, message TEXT, title TEXT, image_url TEXT, seen INTEGER, sender_user_id TEXT, sender_username TEXT, data TEXT, responses TEXT, details TEXT);
         INSERT INTO usrme01_notifications_v2 VALUES ('n1', '2026-03-01T21:00:00.000Z', '', '', 'invite', '', '', 'Join us', 'Invite', '', 0, 'usr_f1', 'Fren1', '{}', '[]', '{}');

         CREATE TABLE usrme01_moderation (user_id TEXT PRIMARY KEY, updated_at TEXT, display_name TEXT, block INTEGER, mute INTEGER);
         INSERT INTO usrme01_moderation VALUES ('usr_bad', '2026-03-01T21:00:00.000Z', 'BadGuy', 1, 0);

         CREATE TABLE usrme01_notes (user_id TEXT PRIMARY KEY, display_name TEXT, note TEXT, created_at TEXT);
         INSERT INTO usrme01_notes VALUES ('usr_f1', 'Fren1', 'Likes tea', '2026-03-01T21:00:00.000Z');

         CREATE TABLE usrme01_profile_bio (user_id TEXT PRIMARY KEY, bio TEXT, checked_at TEXT);
         INSERT INTO usrme01_profile_bio VALUES ('usr_f1', 'VR builder', '2026-03-01T21:00:00.000Z');

         CREATE TABLE usrme01_mutual_graph_friends (friend_id TEXT PRIMARY KEY);
         INSERT INTO usrme01_mutual_graph_friends VALUES ('usr_f1');

         CREATE TABLE usrme01_mutual_graph_links (friend_id TEXT NOT NULL, mutual_id TEXT NOT NULL, PRIMARY KEY (friend_id, mutual_id));
         INSERT INTO usrme01_mutual_graph_links VALUES ('usr_f1', 'usr_f2');

         CREATE TABLE usrme01_mutual_graph_meta (friend_id TEXT PRIMARY KEY, last_fetched_at TEXT, opted_out INTEGER, total_count INTEGER);
         INSERT INTO usrme01_mutual_graph_meta VALUES ('usr_f1', '2026-03-01T21:00:00.000Z', 0, 1);

         CREATE TABLE unknown_custom_table (x INTEGER, y TEXT);
         INSERT INTO unknown_custom_table VALUES (7, 'kept');",
    )
    .expect("seed sqlite");
    drop(conn);

    let (_hold, store) = open_store();
    assert!(SqliteImporter::needs_migration(&sqlite_path, &store).unwrap());

    let report = SqliteImporter::migrate_if_needed(&sqlite_path, &store)
        .unwrap()
        .expect("should run migration");
    assert!(report.is_complete(), "failures: {:?}", report.failures);
    assert!(!SqliteImporter::needs_migration(&sqlite_path, &store).unwrap());
    assert!(SqliteImporter::migrate_if_needed(&sqlite_path, &store)
        .unwrap()
        .is_none());

    // Verify every migrated record through typed repositories!
    let owner = "usr_me-01";
    assert_eq!(
        ConfigRepo::new(&store).get_string("themeMode", "").unwrap(),
        "dark"
    );
    assert_eq!(
        CookiesRepo::new(&store).get_default().unwrap().as_deref(),
        Some("auth=secret")
    );
    assert_eq!(
        WorldsRepo::new(&store)
            .get("wrld_abc")
            .unwrap()
            .unwrap()
            .name,
        "Dreamscape"
    );
    assert_eq!(
        AvatarsRepo::new(&store)
            .get("avtr_xyz")
            .unwrap()
            .unwrap()
            .name,
        "Kitsune"
    );
    assert_eq!(
        AvatarsRepo::new(&store).distinct_tags().unwrap(),
        vec!["main"]
    );
    assert_eq!(
        MemosRepo::new(&store)
            .get_user_memo("usr_f1")
            .unwrap()
            .unwrap()
            .memo,
        "Bestie"
    );
    assert_eq!(
        MemosRepo::new(&store)
            .get_world_memo("wrld_abc")
            .unwrap()
            .unwrap()
            .memo,
        "Quiet spot"
    );
    assert_eq!(
        MemosRepo::new(&store)
            .get_user_note(owner, "usr_f1")
            .unwrap()
            .unwrap()
            .note,
        "Likes tea"
    );
    assert_eq!(FavoritesRepo::new(&store).list_items(1).unwrap().len(), 1);
    assert_eq!(
        BrowseHistoryRepo::new(&store)
            .query(owner, Some(BrowseHistoryKind::World), "", 10)
            .unwrap()[0]
            .view_count,
        4
    );
    assert_eq!(
        ScreenshotFavoritesRepo::new(&store).list().unwrap().len(),
        1
    );
    assert!(
        LocalModerationRepo::new(&store)
            .get(owner, "usr_bad")
            .unwrap()
            .unwrap()
            .block
    );
    assert_eq!(
        ProfileBioRepo::new(&store)
            .get(owner, "usr_f1")
            .unwrap()
            .unwrap()
            .bio,
        "VR builder"
    );
    assert_eq!(
        MutualGraphRepo::new(&store).snapshot(owner).unwrap().links["usr_f1"],
        vec!["usr_f2"]
    );
    assert_eq!(FeedRepo::new(&store).count(owner).unwrap(), 1);
    assert_eq!(
        NotificationsRepo::new(&store).count_unseen(owner).unwrap(),
        1
    );
    assert_eq!(GameLogRepo::new(&store).count(owner).unwrap(), 2);

    // Secondary rollups & world friend visits work immediately post-migration!
    let activity = ActivityRepo::new(&store);
    let cop = activity
        .copresence_summary(&CopresenceSummaryQuery {
            owner_user_id: owner.into(),
            audience: CopresenceAudience::Friends,
            group_by: CopresenceGroupBy::FriendWorld,
            ..CopresenceSummaryQuery::default()
        })
        .unwrap();
    assert_eq!(cop.rows.len(), 1);
    assert_eq!(cop.rows[0].total_minutes, 45);
    assert_eq!(cop.rows[0].world_name, "Dreamscape");

    let wfv = activity.world_friend_visits(owner, "wrld_abc").unwrap();
    assert_eq!(wfv.friend_count, 1);
    assert_eq!(wfv.friends[0].user_id, "usr_f1");

    // Unknown table preserved losslessly in Meta!
    assert!(store
        .get(Partition::Meta, "unknown_custom_table/1")
        .unwrap()
        .is_some());

    // Re-running import explicitly is strictly idempotent (no duplicate rows!).
    let second = SqliteImporter::import(&sqlite_path, &store).unwrap();
    assert_eq!(second.rows, report.rows);
    assert_eq!(FeedRepo::new(&store).count(owner).unwrap(), 1);
    assert_eq!(GameLogRepo::new(&store).count(owner).unwrap(), 2);
    assert_eq!(activity.count_leave_rollups(owner).unwrap(), 1);
}
