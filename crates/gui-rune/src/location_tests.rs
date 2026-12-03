//! Tests moved out of `location.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn sentinels_are_recognised() {
    for (tag, offline, private, traveling) in [
        ("offline", true, false, false),
        ("offline:offline", true, false, false),
        ("private", false, true, false),
        ("private:private", false, true, false),
        ("traveling", false, false, true),
        ("traveling:traveling", false, false, true),
    ] {
        let parsed = parse_location(tag);
        assert_eq!(parsed.is_offline, offline, "{tag}");
        assert_eq!(parsed.is_private, private, "{tag}");
        assert_eq!(parsed.is_traveling, traveling, "{tag}");
        assert!(!parsed.is_real_instance, "{tag}");
    }
}

#[test]
fn a_public_instance_parses_its_world_and_name() {
    let parsed = parse_location("wrld_1:12345~region(us)");
    assert!(parsed.is_real_instance);
    assert_eq!(parsed.world_id, "wrld_1");
    assert_eq!(parsed.instance_id, "12345~region(us)");
    assert_eq!(parsed.instance_name, "12345");
    assert_eq!(parsed.region, "us");
    assert_eq!(parsed.access_type, "public");
    assert_eq!(parsed.access_type_name, "public");
    assert_eq!(parsed.user_id, None);
    assert_eq!(resolve_region(&parsed), "us");
}

#[test]
fn access_types_follow_the_instance_parts() {
    let friends_plus = parse_location("wrld_1:8~hidden(usr_a)");
    assert_eq!(friends_plus.access_type, "friends+");
    assert_eq!(friends_plus.user_id.as_deref(), Some("usr_a"));

    let friends = parse_location("wrld_1:8~friends(usr_b)");
    assert_eq!(friends.access_type, "friends");
    assert_eq!(friends.user_id.as_deref(), Some("usr_b"));

    let invite = parse_location("wrld_1:8~private(usr_c)");
    assert_eq!(invite.access_type, "invite");
    assert_eq!(invite.user_id.as_deref(), Some("usr_c"));

    let invite_plus = parse_location("wrld_1:8~private(usr_c)~canRequestInvite");
    assert_eq!(invite_plus.access_type, "invite+");
    assert!(invite_plus.can_request_invite);

    let group = parse_location("wrld_1:8~group(grp_1)~groupAccessType(plus)");
    assert_eq!(group.access_type, "group");
    assert_eq!(group.access_type_name, "groupPlus");
    assert_eq!(group.group_id.as_deref(), Some("grp_1"));
    assert_eq!(group.user_id, None);

    let group_public = parse_location("wrld_1:8~group(grp_1)~groupAccessType(public)");
    assert_eq!(group_public.access_type_name, "groupPublic");

    // A plain group instance keeps its `group` name.
    let plain_group = parse_location("wrld_1:8~group(grp_1)");
    assert_eq!(plain_group.access_type_name, "group");
}

#[test]
fn hidden_wins_over_group_and_private_wins_over_everything() {
    let both = parse_location("wrld_1:8~hidden(usr_h)~group(grp_1)");
    assert_eq!(both.access_type, "friends+");

    let private_too = parse_location("wrld_1:8~private(usr_p)~friends(usr_f)~hidden(usr_h)");
    assert_eq!(private_too.access_type, "invite");
    assert_eq!(private_too.user_id.as_deref(), Some("usr_p"));
}

#[test]
fn strict_and_age_gate_are_flags() {
    let parsed = parse_location("wrld_1:8~strict~ageGate");
    assert!(parsed.strict);
    assert!(parsed.age_gate);
    assert_eq!(parsed.access_type, "public");
}

#[test]
fn a_short_name_is_split_off_the_tag() {
    let parsed = parse_location("wrld_1:123~&shortName=abc");
    assert_eq!(parsed.short_name, "abc");
    assert_eq!(parsed.world_id, "wrld_1");
    assert_eq!(parsed.instance_id, "123~");
}

#[test]
fn a_world_without_an_instance_still_parses() {
    let parsed = parse_location("wrld_1");
    assert_eq!(parsed.world_id, "wrld_1");
    assert_eq!(parsed.instance_id, "");
    assert_eq!(parsed.access_type, "");
    assert_eq!(resolve_region(&parsed), "");
    assert!(!is_usable_instance(&parsed));
}

#[test]
fn local_and_empty_tags_are_not_real_instances() {
    assert!(!is_real_instance(""));
    assert!(!is_real_instance("   "));
    assert!(!is_real_instance("local"));
    assert!(!is_real_instance("local:1"));
    assert!(!is_real_instance(":"));
    assert!(is_real_instance("WRLD_1:2"));
}

#[test]
fn launch_urls_are_rewritten_to_tags() {
    assert_eq!(
        normalize_launch_url_tag("https://vrchat.com/home/launch?worldId=wrld_1&instanceId=123"),
        "wrld_1:123"
    );
    assert_eq!(
        normalize_launch_url_tag(
            "https://vrchat.com/home/launch?worldId=wrld_1&instanceId=123&shortName=abc"
        ),
        "wrld_1:123&shortName=abc"
    );
    assert_eq!(
        normalize_launch_url_tag("vrchat://launch?id=wrld_1:123"),
        "wrld_1:123"
    );
    assert_eq!(
        normalize_launch_url_tag("vrchat://launch?id=wrld_1:123&shortName=s"),
        "wrld_1:123&shortName=s"
    );
    // A URL without an instance degrades to the world id.
    assert_eq!(
        normalize_launch_url_tag("https://vrchat.com/home/launch?worldId=wrld_1"),
        "wrld_1"
    );
    // Unrelated URLs, hosts and paths are left alone.
    for untouched in [
        "https://example.com/home/launch?worldId=wrld_1&instanceId=1",
        "https://vrchat.com/other?worldId=wrld_1&instanceId=1",
        "wrld_1:123",
        "",
    ] {
        assert_eq!(normalize_launch_url_tag(untouched), untouched);
    }
}

#[test]
fn parse_location_applies_the_url_rewrite() {
    let parsed = parse_location("https://vrchat.com/home/launch?worldId=wrld_9&instanceId=7");
    assert_eq!(parsed.world_id, "wrld_9");
    assert!(parsed.is_real_instance);
}

#[test]
fn display_location_covers_every_branch() {
    assert_eq!(display_location("offline", "W", ""), "Offline");
    assert_eq!(display_location("private", "W", ""), "Private");
    assert_eq!(display_location("traveling", "W", ""), "Traveling");
    assert_eq!(display_location("wrld_1", "The World", ""), "The World");
    assert_eq!(
        display_location("wrld_1:8~region(us)", "The World", ""),
        "The World public"
    );
    assert_eq!(
        display_location("wrld_1:8~group(g)~groupAccessType(public)", "The World", "Group"),
        "The World groupPublic(Group)"
    );
    assert_eq!(display_location("wrld_1", "", ""), "");
}

#[test]
fn location_text_prefers_a_hint_then_the_world_name() {
    let parsed = parse_location("wrld_1:8");
    assert_eq!(location_text(&parsed, Some("Hint"), Some("World"), "public"), "Hint · public");
    assert_eq!(location_text(&parsed, None, Some("World"), "public"), "World · public");
    assert_eq!(location_text(&parsed, None, None, "public"), "wrld_1 · public");
    let world_only = parse_location("wrld_1");
    assert_eq!(location_text(&world_only, Some("Hint"), Some("World"), "public"), "Hint");
    assert_eq!(location_text(&world_only, None, None, "public"), "wrld_1");
    assert_eq!(location_text(&parse_location(""), None, None, "public"), "");
    assert_eq!(location_text(&parse_location("offline"), None, None, "public"), "location.offline");
    // An empty hint is not a hint.
    assert_eq!(location_text(&parsed, Some(""), Some("World"), "public"), "World · public");
}

#[test]
fn statuses_and_sentinels_normalise() {
    assert_eq!(normalize_location_status("OFFLINE:OFFLINE"), "offline");
    assert_eq!(normalize_location_status(" Private "), "private");
    assert_eq!(normalize_location_status("wrld_1:2"), "wrld_1:2");
    assert_eq!(location_sentinel("Traveling"), "traveling");
    assert_eq!(location_sentinel("wrld_1:2"), "");
    assert_eq!(location_sentinel(""), "");
}

#[test]
fn launch_tags_and_usability() {
    let parsed = parse_location("wrld_1:123");
    assert_eq!(launch_tag(&parsed), "wrld_1:123");
    assert!(is_usable_instance(&parsed));

    let world_only = parse_location("wrld_1");
    assert_eq!(launch_tag(&world_only), "wrld_1");
    assert!(!is_usable_instance(&world_only));

    let offline = parse_location("offline");
    assert_eq!(launch_tag(&offline), "offline");
    assert!(!is_usable_instance(&offline));
}

#[test]
fn empty_and_boundary_inputs_do_not_panic() {
    for tag in ["", " ", ":", ":~", "wrld_1:", "~~~", "wrld_1:~~~", "wrld_1:8~hidden(", "wrld_1:8~)"] {
        let parsed = parse_location(tag);
        let _ = launch_tag(&parsed);
        let _ = resolve_region(&parsed);
        let _ = display_location(tag, "", "");
    }
    assert_eq!(normalize_location_value("  wrld_1:1  "), "wrld_1:1");
}
