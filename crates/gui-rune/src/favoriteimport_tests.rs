//! Tests moved out of `favoriteimport.rs` so both files stay inside the
//! 400-line cap.

use super::*;



const AVATAR: &str = "avtr_11111111-2222-3333-4444-555555555555";
const AVATAR_TWO: &str = "avtr_aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const WORLD: &str = "wrld_99999999-8888-7777-6666-555555555555";

#[test]
fn ids_are_extracted_by_kind_and_deduplicated() {
    let input = format!("{AVATAR} {WORLD} {AVATAR} {AVATAR_TWO}");
    assert_eq!(extract_ids(Kind::Avatar, &input), vec![AVATAR, AVATAR_TWO]);
    assert_eq!(extract_ids(Kind::World, &input), vec![WORLD]);
    assert!(extract_ids(Kind::Friend, &input).is_empty());
    // Surrounding text and a too-short id are ignored.
    assert!(extract_ids(Kind::Avatar, "avtr_1111 and nothing").is_empty());
    assert!(extract_ids(Kind::Avatar, "").is_empty());
}

#[test]
fn kinds_round_trip_through_their_keys() {
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.key()), Some(kind));
    }
    assert_eq!(Kind::parse(" vrcplus "), None);
    assert_eq!(Kind::default(), Kind::Avatar);
    assert_eq!(Kind::World.remote_groups_key(), "favoriteWorldGroups");
}

#[test]
fn favorite_types_fall_back_to_the_page_kind() {
    assert_eq!(normalize_favorite_type(Some("vrcPlusWorld"), Kind::Avatar), "vrcPlusWorld");
    assert_eq!(normalize_favorite_type(Some("friend"), Kind::World), "friend");
    assert_eq!(normalize_favorite_type(Some("nonsense"), Kind::World), "world");
    assert_eq!(normalize_favorite_type(None, Kind::Friend), "friend");
}

#[test]
fn the_store_starts_closed_and_opens_a_session() {
    let mut store = ImportStore::default();
    assert!(!store.open);
    store.open_dialog(Kind::World, "  input  ");
    assert!(store.open);
    assert_eq!(store.kind, Kind::World);
    assert_eq!(store.input.text, "input");
    assert_eq!(store.session_id, 1);
    store.close_dialog();
    assert!(!store.open);
    assert_eq!(store.session_id, 2);
    assert_eq!(store.kind, Kind::Avatar);
}

#[test]
fn rows_reject_empty_and_duplicate_ids() {
    let mut store = ImportStore::default();
    store.add_row(Row::default());
    assert!(store.rows.is_empty());
    store.add_row(Row { id: "a".into(), ..Row::default() });
    store.add_row(Row { id: "a".into(), ..Row::default() });
    store.add_row(Row { id: "b".into(), ..Row::default() });
    assert_eq!(store.rows.len(), 2);
    store.remove_row("a");
    assert_eq!(store.rows.len(), 1);
    store.clear_rows();
    assert!(store.rows.is_empty());
}

#[test]
fn errors_are_appended_one_record_at_a_time() {
    let mut store = ImportStore::default();
    store.append_error("");
    assert!(store.errors.is_empty());
    store.append_error("first");
    store.append_error("second\n");
    assert_eq!(store.errors, "first\nsecond\n");
    let record = ImportStore::error_record(Kind::World, "wrld_1", "boom");
    assert_eq!(record, "WorldId: wrld_1\nboom\n\n");
    assert_eq!(ImportStore::error_record(Kind::Avatar, "", "x"), "Avatar\nx\n\n");
}

#[test]
fn progress_and_cancel_follow_the_store() {
    let mut store = ImportStore::default();
    store.set_progress(3, 10);
    store.set_import_progress(1, 4);
    assert_eq!((store.progress, store.progress_total), (3, 10));
    assert_eq!((store.import_progress, store.import_progress_total), (1, 4));
    store.loading = true;
    store.cancel_active_work();
    assert!(!store.loading);
    assert_eq!(store.progress, 0);
    assert_eq!(store.session_id, 1);
    // Reset keeps the dialog open and its kind.
    store.open_dialog(Kind::Friend, "x");
    store.rows.push(Row { id: "a".into(), ..Row::default() });
    store.reset_import_state();
    assert!(store.open);
    assert_eq!(store.kind, Kind::Friend);
    assert!(store.rows.is_empty());
    assert!(store.input.text.is_empty());
}

#[test]
fn the_target_prefers_the_remote_group_then_the_local_one() {
    let remote = vec![RemoteGroup {
        name: "Worlds".into(),
        kind: Some("vrcPlusWorld".into()),
    }];
    let mut store = ImportStore::default();
    assert!(store.target(&remote).is_none());
    store.set_remote_group_name("Worlds");
    assert_eq!(
        store.target(&remote),
        Some(Target::Remote {
            group: "Worlds".into(),
            favorite_type: "vrcPlusWorld".into(),
        })
    );
    // Picking a local group clears the remote one.
    store.set_local_group_id("local-1");
    assert!(store.remote_group_name.is_empty());
    assert_eq!(
        store.target(&remote),
        Some(Target::Local { group: "local-1".into() })
    );
    // A remote name that no group matches falls through to the local one.
    store.set_remote_group_name("Missing");
    store.local_group_id = "local-2".into();
    assert_eq!(
        store.target(&remote),
        Some(Target::Local { group: "local-2".into() })
    );
}

#[test]
fn importing_needs_rows_and_a_target() {
    let remote = vec![RemoteGroup { name: "Avatars".into(), kind: None }];
    let mut store = ImportStore::default();
    assert!(!store.can_import(&remote));
    store.add_row(Row { id: AVATAR.into(), ..Row::default() });
    assert!(!store.can_import(&remote), "no target yet");
    store.set_remote_group_name("Avatars");
    assert!(store.can_import(&remote));
    // A running import disables the button.
    store.loading = true;
    assert!(!store.can_import(&remote));
}

#[test]
fn pending_ids_skip_the_rows_already_processed() {
    let mut store = ImportStore::default();
    store.input.text = format!("{AVATAR} {AVATAR_TWO} {AVATAR_TWO}");
    assert_eq!(store.pending_ids(), vec![AVATAR, AVATAR_TWO]);
    store.add_row(Row { id: AVATAR.into(), ..Row::default() });
    assert_eq!(store.pending_ids(), vec![AVATAR_TWO]);
}
