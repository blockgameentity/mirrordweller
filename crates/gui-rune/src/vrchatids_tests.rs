//! The id checks, including the trimming and case rules the source sets.

use super::*;

const UUID: &str = "00000000-0000-0000-0000-000000000000";

#[test]
fn a_prefixed_canonical_uuid_is_an_id_of_that_entity_only() {
    let user = format!("usr_{UUID}");
    assert!(is_user_id(Some(&user)));
    assert!(!is_world_id(Some(&user)));
    assert!(has_user_id_prefix(Some(&user)));
    assert!(!has_world_id_prefix(Some(&user)));
}

#[test]
fn the_match_ignores_case_and_surrounding_space_but_not_inner_space() {
    let padded = format!("  USR_{}  ", UUID.to_uppercase());
    assert!(is_user_id(Some(&padded)));
    assert!(is_id(Some(&format!("usr_{}", UUID.replace('-', " "))), Entity::User) == false);
}

#[test]
fn an_empty_or_missing_value_is_no_id_and_no_prefix() {
    assert!(!is_user_id(None));
    assert!(!is_user_id(Some("")));
    assert!(!is_user_id(Some("   ")));
    assert!(!has_user_id_prefix(None));
    assert_eq!(normalized(None), "");
    assert_eq!(normalized(Some("  usr_x ")), "usr_x");
}

#[test]
fn every_prefix_is_the_one_the_source_declares() {
    assert_eq!(Entity::User.prefix(), "usr_");
    assert_eq!(Entity::World.prefix(), "wrld_");
    assert_eq!(Entity::Avatar.prefix(), "avtr_");
    assert_eq!(Entity::Group.prefix(), "grp_");
    assert_eq!(Entity::File.prefix(), "file_");
    assert_eq!(Entity::Instance.prefix(), "inst_");
}

