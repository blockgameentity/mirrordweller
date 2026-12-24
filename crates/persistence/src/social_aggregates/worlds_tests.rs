use super::test_support::*;
use super::*;
use crate::ownership::OwnerId;

#[test]
fn favorite_local_supports_kind_action_and_dry_run() {
    let (_dir, db) = test_db("favorite-local-dry-run");

    let output = favorite_local(
        &db,
        &OwnerId::new("usr_test"),
        favorite_friend_input(FavoriteAction::Add, true),
    )
    .unwrap();

    assert!(output.dry_run);
    assert_eq!(output.kind, vrcx_0_core::FavoriteEntityKind::Friend);
    assert_eq!(output.entity_id, "usr_alice");
    assert_eq!(output.action, FavoriteAction::Add);
    assert!(crate::favorites::favorite_list(
        &db,
        Some(&OwnerId::new("usr_test")),
        vrcx_0_core::FavoriteEntityKind::Friend,
    )
    .unwrap()
    .is_empty());

    favorite_local(
        &db,
        &OwnerId::new("usr_test"),
        favorite_friend_input(FavoriteAction::Add, false),
    )
    .unwrap();
    assert_eq!(
        crate::favorites::favorite_list(
            &db,
            Some(&OwnerId::new("usr_test")),
            vrcx_0_core::FavoriteEntityKind::Friend,
        )
        .unwrap()
        .len(),
        1
    );

    favorite_local(
        &db,
        &OwnerId::new("usr_test"),
        favorite_friend_input(FavoriteAction::Remove, true),
    )
    .unwrap();
    assert_eq!(
        crate::favorites::favorite_list(
            &db,
            Some(&OwnerId::new("usr_test")),
            vrcx_0_core::FavoriteEntityKind::Friend,
        )
        .unwrap()
        .len(),
        1
    );

    favorite_local(
        &db,
        &OwnerId::new("usr_test"),
        favorite_friend_input(FavoriteAction::Remove, false),
    )
    .unwrap();
    assert!(crate::favorites::favorite_list(
        &db,
        Some(&OwnerId::new("usr_test")),
        vrcx_0_core::FavoriteEntityKind::Friend,
    )
    .unwrap()
    .is_empty());
}
