//! Tests moved out of `friends.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

fn friend(id: &str, world: &str) -> Value {
    json!({ "id": id, "worldName": world })
}

#[test]
fn strings_normalise_and_world_ids_are_detected() {
    assert_eq!(normalize_string(Some(&json!(" a "))), "a");
    assert_eq!(normalize_string(Some(&json!(42))), "42");
    assert_eq!(normalize_string(Some(&json!(null))), "");
    assert_eq!(normalize_string(None), "");
    assert!(has_world_id_prefix("wrld_1"));
    assert!(has_world_id_prefix(" wrld_1 "));
    assert!(!has_world_id_prefix("usr_1"));
    assert_eq!(
        world_id_candidate(&["usr_1".into(), "wrld_2".into()]),
        "wrld_2"
    );
    assert_eq!(world_id_candidate(&["usr_1".into()]), "");
    assert!(is_raw_world_reference("wrld_1"));
    assert!(!is_raw_world_reference("The World"));
}

#[test]
fn display_text_reads_names_out_of_objects() {
    assert_eq!(normalize_display_text(Some(&json!("  x  "))), "x");
    assert_eq!(normalize_display_text(Some(&json!({ "name": "N" }))), "N");
    assert_eq!(normalize_display_text(Some(&json!({ "displayName": "D" }))), "D");
    assert_eq!(normalize_display_text(Some(&json!({ "worldName": "W" }))), "W");
    assert_eq!(normalize_display_text(Some(&json!({ "groupName": "G" }))), "G");
    assert_eq!(normalize_display_text(Some(&json!({ "shortCode": "S" }))), "S");
    assert_eq!(
        normalize_display_text(Some(&json!({ "$location": { "worldName": "L" } }))),
        "L"
    );
    // The first usable field wins; empty strings are skipped.
    assert_eq!(
        normalize_display_text(Some(&json!({ "name": "", "displayName": "D" }))),
        "D"
    );
    assert_eq!(normalize_display_text(Some(&json!({}))), "");
    assert_eq!(normalize_display_text(Some(&json!(42))), "42");
    assert_eq!(normalize_display_text(None), "");
}

#[test]
fn world_names_skip_raw_ids() {
    assert_eq!(
        display_world_name(&[Some(&json!("wrld_1")), Some(&json!("Real Name"))]),
        "Real Name"
    );
    assert_eq!(display_world_name(&[Some(&json!("wrld_1"))]), "");
    assert_eq!(display_world_name(&[]), "");
}

#[test]
fn friend_names_read_every_shape() {
    assert_eq!(friend_world_name(Some(&json!({ "worldName": "W" }))), "W");
    assert_eq!(friend_world_name(Some(&json!({ "world": { "name": "W" } }))), "W");
    assert_eq!(friend_world_name(Some(&json!({ "locationName": "W" }))), "W");
    assert_eq!(friend_world_name(Some(&json!({}))), "");
    assert_eq!(friend_world_name(None), "");

    assert_eq!(friend_group_name(Some(&json!({ "groupName": "G" }))), "G");
    assert_eq!(
        friend_group_name(Some(&json!({ "group": { "displayName": "G" } }))),
        "G"
    );
    assert_eq!(friend_group_name(Some(&json!({ "group": { "name": "G" } }))), "G");
    assert_eq!(friend_group_name(None), "");
}

#[test]
fn friends_dedupe_by_id_but_keep_id_less_rows() {
    let rows = vec![
        friend("usr_1", "A"),
        friend("usr_1", "B"),
        json!({ "worldName": "no id" }),
        json!({ "worldName": "still no id" }),
    ];
    let unique = unique_friends_by_id(&rows);
    assert_eq!(unique.len(), 3);
    // The first duplicate wins.
    assert_eq!(unique[0]["worldName"], json!("A"));
    assert!(unique_friends_by_id(&[]).is_empty());
}

#[test]
fn location_targets_describe_a_location() {
    let public = location_target("wrld_1:8~region(us)");
    assert_eq!(public.world_id, "wrld_1");
    assert_eq!(public.instance_id, "8~region(us)");
    assert_eq!(public.access_type_name, "public");
    assert!(!public.is_offline && !public.is_private && !public.is_traveling);

    let private = location_target("private");
    assert!(private.is_private);
    assert!(private.world_id.is_empty());

    let empty = location_target("");
    assert!(empty.is_offline);
    assert!(empty.world_id.is_empty());

    let group = location_target("wrld_1:8~group(grp_9)~groupAccessType(plus)");
    assert_eq!(group.group_id, "grp_9");
    assert_eq!(group.access_type_name, "groupPlus");

    let traveling = location_target("traveling");
    assert!(traveling.is_traveling);
}

#[test]
fn friends_partition_by_private_location() {
    let rows = vec![friend("usr_1", "A"), friend("usr_2", "B")];
    let partition = partition_by_private_location(&rows, |id| {
        if id == "usr_2" {
            "private".to_owned()
        } else {
            "wrld_1:8".to_owned()
        }
    });
    assert_eq!(partition.visible.len(), 1);
    assert_eq!(partition.private.len(), 1);
    assert_eq!(partition.private[0]["id"], json!("usr_2"));
    assert!(partition_by_private_location(&[], |_| String::new()).visible.is_empty());
}

#[test]
fn summaries_cover_each_sentinel() {
    let offline = summarize_location("", None);
    assert_eq!(offline.label, "Offline");
    assert!(offline.meta.is_empty());
    assert_eq!(summarize_location("offline", None).label, "Offline");
    assert_eq!(summarize_location("private", None).label, "Private");

    let traveling = summarize_location("traveling", Some(&json!({ "worldName": "W" })));
    assert_eq!(traveling.label, "Traveling");
    assert_eq!(traveling.meta, "W");
    // With no world name the raw location stands in.
    let bare = summarize_location("traveling", None);
    assert_eq!(bare.meta, "traveling");

    let real = summarize_location(
        "wrld_1:8~region(us)",
        Some(&json!({ "worldName": "W", "groupName": "G" })),
    );
    assert_eq!(real.label, "W");
    assert_eq!(real.meta, "G · public · 8");

    // Without a group the meta starts at the access type.
    let no_group = summarize_location("wrld_1:8~region(us)", Some(&json!({ "worldName": "W" })));
    assert_eq!(no_group.meta, "public · 8");
}

#[test]
fn the_world_dialog_target_prefers_a_real_instance() {
    assert_eq!(
        world_dialog_target(&location_target("wrld_1:8~region(us)")),
        "wrld_1:8~region(us)"
    );
    assert_eq!(world_dialog_target(&location_target("wrld_1")), "wrld_1");
    assert_eq!(world_dialog_target(&location_target("offline")), "");
    assert_eq!(world_dialog_target(&location_target("private")), "");
    assert_eq!(world_dialog_target(&location_target("")), "");
}

#[test]
fn language_rows_and_status_descriptions() {
    let shaped = json!({
        "profileLanguageTags": [
            { "name": "English", "value": "EN" },
            { "name": "  ", "value": "X" },
            { "name": "Japanese", "value": "JA" }
        ],
        "statusDescription": "  hi  "
    });
    assert_eq!(
        language_rows(Some(&shaped)),
        vec![
            ("English".to_owned(), "EN".to_owned()),
            ("Japanese".to_owned(), "JA".to_owned()),
        ]
    );
    assert!(language_rows(None).is_empty());
    assert!(language_rows(Some(&json!({}))).is_empty());
    assert_eq!(status_description(Some(&shaped)), "hi");
    assert_eq!(status_description(Some(&json!({}))), "");
    assert_eq!(status_description(None), "");
}

#[test]
fn empty_array_and_dedupe_follow_the_web_behaviour() {
    assert_eq!(empty_array(Some(&json!([1, 2]))), vec![json!(1), json!(2)]);
    assert!(empty_array(Some(&json!("nope"))).is_empty());
    assert!(empty_array(None).is_empty());

    let items = vec![
        json!({ "id": "a", "v": 1 }),
        json!({ "id": "b", "v": 2 }),
        json!({ "id": "a", "v": 3 }),
        json!({ "v": 4 }),
        json!({ "id": "", "v": 5 }),
    ];
    let deduped = dedupe_by_id(&items);
    // Id-less rows are dropped entirely here, unlike `uniqueFriendsById`.
    assert_eq!(deduped.len(), 2);
    // The map keeps insertion order of first appearance but the last value.
    assert_eq!(deduped[0]["v"], json!(3));
    assert_eq!(deduped[1]["v"], json!(2));
    assert!(dedupe_by_id(&[]).is_empty());
}

#[test]
fn the_id_prefixes_are_the_vrchat_ones() {
    let prefixes: Vec<&str> = VRCHAT_ID_PREFIX.iter().map(|(_, p)| *p).collect();
    assert_eq!(prefixes, vec!["usr_", "wrld_", "avtr_", "grp_", "file_", "inst_"]);
}
