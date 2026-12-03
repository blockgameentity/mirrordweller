//! The relay links, including everything the parser must reject.

use super::*;

const WORLD: &str = "wrld_00000000-0000-0000-0000-000000000000";

fn link(instance: &str, short: &str, token: Option<&str>) -> InstanceLink {
    InstanceLink {
        world_id: WORLD.to_owned(),
        instance_id: instance.to_owned(),
        short_name: short.to_owned(),
        launch_token: token.map(str::to_owned),
    }
}

#[test]
fn a_valid_link_round_trips_through_the_relay_url() {
    let original = link("12345~region(us)", "my-name", Some("tok"));
    let url = instance_deep_link(&original);
    assert_eq!(
        url,
        "https://open.vrcx-0.dev/instance/wrld_00000000-0000-0000-0000-000000000000\
         ?instanceId=12345~region(us)&shortName=my-name&launchToken=tok"
    );
    assert_eq!(parse_instance_link(&url), Some(original));
}

#[test]
fn an_absent_or_empty_token_is_left_out_of_the_url() {
    let url = instance_deep_link(&link("123", "", None));
    assert_eq!(
        url,
        "https://open.vrcx-0.dev/instance/wrld_00000000-0000-0000-0000-000000000000?instanceId=123"
    );
    let parsed = parse_instance_link(&url).expect("valid");
    assert_eq!(parsed.instance_id, "123");
    assert_eq!(parsed.short_name, "");
}

#[test]
fn a_non_world_or_dirty_instance_is_not_a_link() {
    assert_eq!(instance_deep_link(&link("", "", None)), "");
    assert_eq!(instance_deep_link(&link("a b", "", None)), "");
    assert_eq!(instance_deep_link(&link("a/b", "", None)), "");
    assert_eq!(instance_deep_link(&link("a&b", "", None)), "");
    assert_eq!(instance_deep_link(&link("123", "a b", None)), "");
    assert_eq!(instance_deep_link(&link("123", "", Some("a b"))), "");
    assert_eq!(instance_deep_link(&link("123", "", Some("a\u{7}"))), "");
    let mut wrong_world = link("123", "", None);
    wrong_world.world_id = "wrld_nope".to_owned();
    assert_eq!(instance_deep_link(&wrong_world), "");
    // A world id with surrounding space is rejected even though it is valid.
    let mut padded = link("123", "", None);
    padded.world_id = format!(" {WORLD}");
    assert_eq!(instance_deep_link(&padded), "");
}

#[test]
fn the_parser_rejects_a_foreign_origin_fragment_credentials_and_repeats() {
    let good = "https://open.vrcx-0.dev/instance/wrld_00000000-0000-0000-0000-000000000000?instanceId=1";
    assert!(parse_instance_link(good).is_some());
    assert_eq!(parse_instance_link("not a url"), None);
    assert_eq!(parse_instance_link("https://example.com/instance/x?instanceId=1"), None);
    assert_eq!(parse_instance_link(&format!("{good}#frag")), None);
    assert_eq!(
        parse_instance_link(
            "https://user:pw@open.vrcx-0.dev/instance/wrld_00000000-0000-0000-0000-000000000000?instanceId=1"
        ),
        None
    );
    assert_eq!(
        parse_instance_link(
            "https://open.vrcx-0.dev/world/wrld_00000000-0000-0000-0000-000000000000?instanceId=1"
        ),
        None
    );
    assert_eq!(parse_instance_link(&format!("{good}&instanceId=2")), None);
    assert_eq!(parse_instance_link(&format!("{good}&shortName=a&shortName=b")), None);
    // A missing instanceId is not a link either.
    assert_eq!(
        parse_instance_link("https://open.vrcx-0.dev/instance/wrld_00000000-0000-0000-0000-000000000000"),
        None
    );
}

#[test]
fn entity_links_are_the_trimmed_id_on_the_relay_and_empty_when_invalid() {
    assert_eq!(
        world_deep_link(WORLD),
        format!("https://open.vrcx-0.dev/world/{WORLD}")
    );
    assert_eq!(world_deep_link(" wrld_nope "), "");
    assert_eq!(avatar_deep_link("avtr_nope"), "");
    assert_eq!(
        avatar_deep_link("avtr_00000000-0000-0000-0000-000000000000"),
        "https://open.vrcx-0.dev/avatar/avtr_00000000-0000-0000-0000-000000000000"
    );
}

