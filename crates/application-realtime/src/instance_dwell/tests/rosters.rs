use super::*;

#[test]
fn roster_join_time_is_projected_only_for_current_friends() {
    let registry = InstanceDwellRegistry::new();
    let friends = HashMap::from([(
        "usr_friend".to_string(),
        friend("usr_friend", "online", "private"),
    )]);
    registry.sync_friends(&places_from_records(&friends, 5_000));

    registry.observe_roster(&roster(
        "wrld_a:1",
        &[("usr_friend", 1_000), ("usr_stranger", 2_000)],
    ));
    let snapshot = registry.snapshot();
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].user_id, "usr_friend");
    assert_eq!(snapshot[0].location, "wrld_a:1");
    assert_eq!(snapshot[0].since_ms, Some(1_000));

    registry.observe_roster(&roster("wrld_a:1", &[]));
    assert_eq!(registry.snapshot()[0].since_ms, None);
}

#[test]
fn local_roster_replaces_the_start_with_the_current_join() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 5_000),
    );

    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 9_000)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(9_000));
}

#[test]
fn game_exit_restores_remote_time_and_rejects_stale_local_rosters() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 5_000),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    vrcx_0_contracts::InstanceRosterObserver::on_game_running(&registry, false);
    registry.observe_roster(&InstanceRosterSnapshot::default());
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    assert_eq!(registry.snapshot()[0].since_ms, Some(5_000));
    assert_eq!(
        registry.snapshot()[0].source,
        FriendLocationTimeSource::Realtime
    );
    assert_eq!(registry.tracked_count(), (1, 0));
}

#[test]
fn self_leaving_releases_local_mode_to_the_latest_remote_presence() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 5_000),
    );
    let mut traveling = friend("usr_a", "online", "traveling");
    traveling.presence.traveling_to_location = "wrld_a:1".into();
    registry.observe_friend("usr_a", &place_from_record(&traveling, 7_000));
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 9_000),
    );

    registry.observe_roster(&InstanceRosterSnapshot::default());

    assert_eq!(registry.snapshot()[0].since_ms, Some(9_000));
}

#[test]
fn friend_leaving_restarts_the_latest_remote_instance_time() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 5_000),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_b:2"), 9_000),
    );
    assert_eq!(registry.snapshot()[0].location, "wrld_a:1");
    let before_leave = chrono::Utc::now().timestamp_millis();
    registry.observe_roster(&InstanceRosterSnapshot {
        departed_user_ids: vec!["usr_a".into()],
        ..roster("wrld_a:1", &[])
    });

    assert_eq!(registry.snapshot()[0].location, "wrld_b:2");
    assert!(registry.snapshot()[0].since_ms.unwrap() >= before_leave);
}

#[test]
fn new_instance_roster_does_not_reuse_previous_instance_members() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_b:2"), 100_000),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    registry.observe_roster(&roster("wrld_b:2", &[]));
    assert_eq!(registry.tracked_count(), (1, 0));
    assert_eq!(registry.snapshot()[0].since_ms, Some(100_000));

    registry.observe_roster(&roster("wrld_b:2", &[("usr_a", 100_500)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(100_500));
}

#[test]
fn game_exit_discards_roster_members_before_the_next_instance() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_b:2"), 100_000),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    vrcx_0_contracts::InstanceRosterObserver::on_game_running(&registry, false);
    assert_eq!(registry.tracked_count(), (1, 0));

    vrcx_0_contracts::InstanceRosterObserver::on_game_running(&registry, true);
    registry.observe_roster(&roster("wrld_b:2", &[]));
    registry.observe_roster(&roster("wrld_b:2", &[("usr_a", 100_500)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(100_500));
}

#[test]
fn game_start_in_another_instance_preserves_remote_friend_timers() {
    let registry = InstanceDwellRegistry::new();
    for (user_id, observed_ms) in [("usr_a", 1_000), ("usr_b", 2_000)] {
        registry.observe_friend(
            user_id,
            &place_from_record(&friend(user_id, "online", "wrld_friends:1"), observed_ms),
        );
    }
    vrcx_0_contracts::InstanceRosterObserver::on_game_running(&registry, false);
    let before = registry.snapshot();

    vrcx_0_contracts::InstanceRosterObserver::on_game_running(&registry, true);
    registry.observe_roster(&roster("wrld_self:2", &[]));

    assert_eq!(registry.snapshot(), before);
    assert!(before
        .iter()
        .all(|entry| entry.source == FriendLocationTimeSource::Realtime));
}

#[test]
fn local_roster_overrides_conflicting_remote_presence() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_remote",
        &place_from_record(&friend("usr_remote", "online", "wrld_far:9"), 3_000),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_remote", 1_000)]));

    assert_eq!(registry.snapshot()[0].location, "wrld_a:1");
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
}

#[test]
fn forgetting_and_clearing_remove_tracked_friends() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
    );
    assert_eq!(registry.forget_friend("usr_a").unwrap(), []);
    assert_eq!(registry.forget_friend("usr_a"), None);

    registry.observe_friend(
        "usr_b",
        &place_from_record(&friend("usr_b", "online", "wrld_b:2"), 2_000),
    );
    registry.clear();
    assert!(registry.snapshot().is_empty());
    assert_eq!(registry.tracked_count(), (0, 0));
}

#[test]
fn baseline_reconnect_preserves_time_until_the_registry_is_cleared() {
    let registry = InstanceDwellRegistry::new();
    let friends = HashMap::from([("usr_a".to_string(), friend("usr_a", "online", "wrld_a:1"))]);

    registry.sync_friends(&places_from_records(&friends, 1_000));
    assert_eq!(
        registry.sync_friends(&places_from_records(&friends, 5_000)),
        None
    );
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));

    registry.clear();
    let snapshot = registry
        .sync_friends(&places_from_records(&friends, 8_000))
        .unwrap();
    assert_eq!(snapshot[0].since_ms, Some(8_000));
}
