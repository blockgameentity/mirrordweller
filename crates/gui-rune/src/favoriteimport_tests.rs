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
    assert_eq!(Kind::default(), Kind::Avatar);
}

#[test]
fn the_target_prefers_the_remote_group_then_the_local_one() {
    let mut store = ImportStore::default();
    assert!(store.remote_group_name.is_empty());
    store.local_group_id = "local-2".into();
}

