//! The legacy tag builder, and its agreement with the parser.

use super::*;
use crate::location::parse_location;

#[test]
fn a_public_instance_with_a_name_and_region_is_just_the_two_segments() {
    let tag = build_legacy_instance_tag(&LegacyInstanceTag {
        instance_name: "12345",
        access_type: "public",
        region: "US West",
        ..LegacyInstanceTag::default()
    });
    assert_eq!(tag, "12345~region(us)");
}

#[test]
fn each_private_access_type_writes_its_own_segment() {
    let base = LegacyInstanceTag {
        access_type: "friends+",
        user_id: Some("usr_a"),
        ..LegacyInstanceTag::default()
    };
    assert_eq!(build_legacy_instance_tag(&base), "~hidden(usr_a)");
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "friends",
            ..base
        }),
        "~friends(usr_a)"
    );
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "invite",
            ..base
        }),
        "~private(usr_a)"
    );
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "invite+",
            ..base
        }),
        "~private(usr_a)~canRequestInvite"
    );
}

#[test]
fn a_group_instance_carries_its_group_and_access_type() {
    let tag = build_legacy_instance_tag(&LegacyInstanceTag {
        access_type: "group",
        group_id: Some("grp_1"),
        group_access_type: Some("members"),
        ..LegacyInstanceTag::default()
    });
    assert_eq!(tag, "~group(grp_1)~groupAccessType(members)");
}

#[test]
fn the_optional_segments_only_appear_where_the_source_puts_them() {
    // An age gate alone does nothing: it needs a group instance.
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "public",
            age_gate: true,
            ..LegacyInstanceTag::default()
        }),
        ""
    );
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "group",
            group_id: Some("grp_1"),
            group_access_type: Some("members"),
            age_gate: true,
            ..LegacyInstanceTag::default()
        }),
        "~group(grp_1)~groupAccessType(members)~ageGate"
    );
    // Strict needs invite or friends.
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "public",
            strict: true,
            ..LegacyInstanceTag::default()
        }),
        ""
    );
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "friends",
            user_id: Some("usr_a"),
            strict: true,
            ..LegacyInstanceTag::default()
        }),
        "~friends(usr_a)~strict"
    );
    // An unknown region contributes nothing.
    assert_eq!(
        build_legacy_instance_tag(&LegacyInstanceTag {
            access_type: "public",
            region: "Mars",
            ..LegacyInstanceTag::default()
        }),
        ""
    );
}

#[test]
fn every_region_maps_to_the_code_the_source_declares() {
    assert_eq!(region_code("US West"), Some("us"));
    assert_eq!(region_code("US East"), Some("use"));
    assert_eq!(region_code("Europe"), Some("eu"));
    assert_eq!(region_code("Japan"), Some("jp"));
    assert_eq!(region_code("europe"), None);
    assert_eq!(region_code(""), None);
}

#[test]
fn the_parser_reads_back_what_the_builder_writes() {
    let tag = build_legacy_instance_tag(&LegacyInstanceTag {
        instance_name: "8",
        access_type: "friends+",
        user_id: Some("usr_a"),
        region: "Europe",
        ..LegacyInstanceTag::default()
    });
    let full = format!("wrld_1:{tag}");
    let parsed = parse_location(&full);
    assert_eq!(parsed.world_id, "wrld_1");
    assert_eq!(parsed.hidden_id.as_deref(), Some("usr_a"));
    assert_eq!(parsed.access_type, "friends+");
    assert_eq!(parsed.region, "eu");
}

