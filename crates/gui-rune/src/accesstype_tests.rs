//! The access map, checked against the source's nine entries.

use super::*;

#[test]
fn every_wire_value_round_trips() {
    assert_eq!(AccessType::ALL.len(), 9);
    for kind in AccessType::ALL {
        assert_eq!(AccessType::parse(kind.wire()), Some(kind), "{}", kind.wire());
    }
    assert_eq!(AccessType::parse(""), None);
    assert_eq!(AccessType::parse("Public"), None);
}

#[test]
fn the_plus_types_keep_their_plus_in_the_wire_value_and_lose_it_in_the_label() {
    assert_eq!(AccessType::FriendsPlus.wire(), "friends+");
    assert_eq!(AccessType::FriendsPlus.label(), "Friends+");
    assert_eq!(AccessType::Invite.label(), "Invite");
    assert_eq!(AccessType::GroupMembers.label(), "Group Members");
    assert_eq!(AccessType::GroupPlus.label(), "Group+");
}

