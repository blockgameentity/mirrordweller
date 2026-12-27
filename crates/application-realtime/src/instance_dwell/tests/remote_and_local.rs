use super::*;

#[test]
fn friend_snapshot_contains_every_current_friend() {
    let registry = InstanceDwellRegistry::new();
    let friends = HashMap::from([
        (
            "usr_online".to_string(),
            friend("usr_online", "online", "wrld_a:1"),
        ),
        (
            "usr_offline".to_string(),
            friend("usr_offline", "offline", "offline"),
        ),
    ]);

    let snapshot = registry
        .sync_friends(&places_from_records(&friends, 5_000))
        .unwrap();

    assert_eq!(snapshot.len(), 2);
    assert_eq!(snapshot[0].user_id, "usr_offline");
    assert_eq!(snapshot[0].since_ms, None);
    assert_eq!(snapshot[1].user_id, "usr_online");
    assert_eq!(snapshot[1].location, "wrld_a:1");
    assert_eq!(snapshot[1].since_ms, Some(5_000));

    assert_eq!(
        registry.sync_friends(&places_from_records(&HashMap::new(), 6_000)),
        Some(vec![])
    );
}

#[test]
fn repeated_observation_in_the_same_instance_keeps_the_start() {
    let registry = InstanceDwellRegistry::new();
    let record = friend("usr_a", "online", "wrld_a:1");
    registry.observe_friend("usr_a", &place_from_record(&record, 1_000));

    assert_eq!(
        registry.observe_friend("usr_a", &place_from_record(&record, 8_000)),
        None
    );
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
}

#[test]
fn local_mode_ignores_remote_location_and_state_changes() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 500),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    for record in [
        friend("usr_a", "online", "traveling"),
        friend("usr_a", "offline", "offline"),
        friend("usr_a", "online", "wrld_b:2"),
    ] {
        assert_eq!(
            registry.observe_friend("usr_a", &place_from_record(&record, 18_001_000)),
            None
        );
        let snapshot = registry.snapshot();
        assert_eq!(snapshot[0].location, "wrld_a:1");
        assert_eq!(snapshot[0].since_ms, Some(1_000));
    }
}

#[test]
fn local_mode_friend_leave_restarts_remote_time_without_another_ws_event() {
    let registry = InstanceDwellRegistry::new();
    let record = friend("usr_a", "online", "wrld_a:1");
    registry.observe_friend("usr_a", &place_from_record(&record, 500));
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));
    let before_leave = chrono::Utc::now().timestamp_millis();

    registry.observe_roster(&InstanceRosterSnapshot {
        departed_user_ids: vec!["usr_a".into()],
        ..roster("wrld_a:1", &[])
    });

    let restarted_at = registry.snapshot()[0].since_ms.unwrap();
    assert!(restarted_at >= before_leave);
    assert!(restarted_at <= chrono::Utc::now().timestamp_millis());
    registry.observe_friend("usr_a", &place_from_record(&record, restarted_at + 5_000));
    assert_eq!(registry.snapshot()[0].since_ms, Some(restarted_at));
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_b:2"), restarted_at + 8_000),
    );
    assert_eq!(registry.snapshot()[0].since_ms, Some(restarted_at + 8_000));
}

#[test]
fn local_mode_self_leave_does_not_restart_other_friends() {
    for next in [
        roster("traveling", &[]),
        roster("wrld_b:2", &[]),
        InstanceRosterSnapshot::default(),
        InstanceRosterSnapshot {
            entered_at: "1970-01-01T00:00:20Z".into(),
            ..roster("wrld_a:1", &[])
        },
    ] {
        let registry = InstanceDwellRegistry::new();
        registry.observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 5_000),
        );
        registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

        registry.observe_roster(&next);

        assert_eq!(registry.snapshot()[0].location, "wrld_a:1");
        assert_eq!(registry.snapshot()[0].since_ms, Some(5_000));
    }
}

#[test]
fn local_mode_new_join_replaces_the_previous_visit_even_in_one_snapshot() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 500),
    );
    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 1_000)]));

    registry.observe_roster(&roster("wrld_a:1", &[("usr_a", 20_000)]));

    assert_eq!(registry.snapshot()[0].since_ms, Some(20_000));
}

#[test]
fn moving_to_another_instance_restarts_the_timer() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
    );
    let snapshot = registry
        .observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "online", "wrld_b:2"), 7_000),
        )
        .unwrap();

    assert_eq!(snapshot[0].location, "wrld_b:2");
    assert_eq!(snapshot[0].since_ms, Some(7_000));
}

#[test]
fn traveling_arrival_restarts_the_timer_even_for_the_same_target() {
    let registry = InstanceDwellRegistry::new();
    let mut traveling = friend("usr_a", "online", "traveling");
    traveling.presence.traveling_to_location = "wrld_a:1".to_string();
    registry.observe_friend("usr_a", &place_from_record(&traveling, 1_000));
    assert_eq!(registry.snapshot()[0].location, "wrld_a:1");
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));

    let arrived = friend("usr_a", "online", "wrld_a:1");
    let snapshot = registry
        .observe_friend("usr_a", &place_from_record(&arrived, 7_000))
        .unwrap();

    assert_eq!(snapshot[0].location, "wrld_a:1");
    assert_eq!(snapshot[0].since_ms, Some(7_000));
}

#[test]
fn pending_offline_preserves_the_start_until_offline_is_confirmed() {
    let registry = InstanceDwellRegistry::new();
    let online = friend("usr_a", "online", "wrld_a:1");
    registry.observe_friend("usr_a", &place_from_record(&online, 1_000));
    let mut pending = online.clone();
    pending
        .record
        .extra
        .insert("pendingOffline".into(), serde_json::Value::Bool(true));

    assert_eq!(
        registry.observe_friend("usr_a", &place_from_record(&pending, 5_000)),
        None
    );
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));

    assert_eq!(
        registry.observe_friend("usr_a", &place_from_record(&online, 6_000)),
        None
    );
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));

    let snapshot = registry
        .observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "offline", "offline"), 7_000),
        )
        .unwrap();
    assert_eq!(snapshot[0].since_ms, None);
}

#[test]
fn returning_online_restarts_even_when_the_location_is_unchanged() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
    );
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "offline", "wrld_a:1"), 5_000),
    );
    let snapshot = registry
        .observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 8_000),
        )
        .unwrap();

    assert_eq!(snapshot[0].since_ms, Some(8_000));
}
