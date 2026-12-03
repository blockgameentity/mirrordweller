//! The web URLs the shell opens.

use super::*;

#[test]
fn an_entity_url_is_its_home_page_with_the_id_percent_encoded() {
    assert_eq!(
        world_url("wrld_abc"),
        "https://vrchat.com/home/world/wrld_abc"
    );
    assert_eq!(user_url("usr_1"), "https://vrchat.com/home/user/usr_1");
    assert_eq!(avatar_url("avtr_1"), "https://vrchat.com/home/avatar/avtr_1");
    assert_eq!(group_url("grp_1"), "https://vrchat.com/home/group/grp_1");
    assert_eq!(
        group_calendar_url("grp_1", "evt_1"),
        "https://vrchat.com/home/group/grp_1/calendar/evt_1"
    );
    // An id with a slash in it must not escape its segment.
    assert_eq!(world_url("a/b"), "https://vrchat.com/home/world/a%2Fb");
}

#[test]
fn the_launch_url_only_carries_a_non_empty_instance_and_short_name() {
    assert_eq!(
        launch_url(LaunchUrl {
            world_id: "wrld_1",
            ..LaunchUrl::default()
        }),
        "https://vrchat.com/home/launch?worldId=wrld_1"
    );
    assert_eq!(
        launch_url(LaunchUrl {
            world_id: "wrld_1",
            instance_id: "123~region(us)",
            short_name: "",
        }),
        "https://vrchat.com/home/launch?worldId=wrld_1&instanceId=123~region(us)"
    );
    assert_eq!(
        launch_url(LaunchUrl {
            world_id: "wrld_1",
            instance_id: "123",
            short_name: "ab cd",
        }),
        "https://vrchat.com/home/launch?worldId=wrld_1&instanceId=123&shortName=ab%20cd"
    );
}

#[test]
fn the_account_pages_are_the_two_the_source_names() {
    assert_eq!(password_url(), "https://vrchat.com/home/password");
    assert_eq!(register_url(), "https://vrchat.com/register");
}

