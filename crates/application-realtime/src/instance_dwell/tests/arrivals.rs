use super::*;

#[test]
fn entering_a_friends_instance_preserves_the_existing_dwell_start() {
    for publish_empty_roster_first in [false, true] {
        let registry = InstanceDwellRegistry::new();
        let record = friend("usr_a", "online", "wrld_a:1");
        let started_at = 1_000;
        let entered_at = started_at + 30 * 60_000;
        let observed_join = entered_at + 12_000;
        registry.observe_friend("usr_a", &place_from_record(&record, started_at));
        if publish_empty_roster_first {
            registry.observe_roster(&entered_roster("wrld_a:1", entered_at, &[]));
        }

        let local = entered_roster("wrld_a:1", entered_at, &[("usr_a", observed_join)]);
        registry.observe_roster(&local);

        assert_eq!(registry.snapshot()[0].since_ms, Some(started_at));
        assert_eq!(
            registry.snapshot()[0].source,
            FriendLocationTimeSource::GameLog
        );
        registry.observe_roster(&local);
        registry.observe_friend("usr_a", &place_from_record(&record, observed_join + 60_000));
        assert_eq!(registry.snapshot()[0].since_ms, Some(started_at));
        registry.observe_roster(&InstanceRosterSnapshot::default());
        assert_eq!(registry.snapshot()[0].since_ms, Some(started_at));
    }
}

#[test]
fn inherited_local_start_is_stable_through_remote_changes_and_other_joins() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
    );
    registry.observe_friend(
        "usr_b",
        &place_from_record(&friend("usr_b", "online", "wrld_b:2"), 1_000),
    );
    registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));

    for record in [
        friend("usr_a", "online", "traveling"),
        friend("usr_a", "offline", "offline"),
        friend("usr_a", "online", "wrld_b:2"),
        friend("usr_a", "online", "wrld_a:1"),
    ] {
        registry.observe_friend("usr_a", &place_from_record(&record, 9_000));
        registry.observe_roster(&entered_roster(
            "wrld_a:1",
            5_000,
            &[("usr_a", 6_000), ("usr_b", 10_000)],
        ));
        let times = registry.snapshot();
        assert_eq!(times[0].since_ms, Some(1_000));
        assert_eq!(times[0].location, "wrld_a:1");
        assert_eq!(times[1].since_ms, Some(10_000));
    }
}

#[test]
fn local_arrival_only_inherits_present_time_known_before_self_entry() {
    let mut traveling = friend("usr_a", "online", "traveling");
    traveling.presence.traveling_to_location = "wrld_a:1".into();
    for (record, observed_at) in [
        (traveling, 1_000),
        (friend("usr_a", "online", "wrld_a:2"), 1_000),
        (friend("usr_a", "offline", "wrld_a:1"), 1_000),
        (friend("usr_a", "online", "private"), 1_000),
        (friend("usr_a", "online", "wrld_a:1"), 0),
        (friend("usr_a", "online", "wrld_a:1"), 5_001),
    ] {
        let registry = InstanceDwellRegistry::new();
        registry.observe_friend("usr_a", &place_from_record(&record, observed_at));
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
        assert_eq!(registry.snapshot()[0].since_ms, Some(6_000));
    }

    for entered_at in ["", "invalid"] {
        let registry = InstanceDwellRegistry::new();
        registry.observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
        );
        registry.observe_roster(&InstanceRosterSnapshot {
            entered_at: entered_at.into(),
            ..roster("wrld_a:1", &[("usr_a", 6_000)])
        });
        assert_eq!(registry.snapshot()[0].since_ms, Some(6_000));
    }
}

#[test]
fn remote_departure_before_local_observation_cancels_the_arrival_start() {
    let registry = InstanceDwellRegistry::new();
    let record = friend("usr_a", "online", "wrld_a:1");
    registry.observe_friend("usr_a", &place_from_record(&record, 1_000));
    registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[]));
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "offline", "offline"), 5_100),
    );
    registry.observe_friend("usr_a", &place_from_record(&record, 5_200));
    registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(6_000));
}

#[test]
fn a_new_local_join_cannot_reuse_an_inherited_start() {
    for publish_leave_first in [false, true] {
        let registry = InstanceDwellRegistry::new();
        registry.observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
        );
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
        assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
        if publish_leave_first {
            registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[]));
        }
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 9_000)]));
        assert_eq!(registry.snapshot()[0].since_ms, Some(9_000));
    }
}

#[test]
fn a_batched_departure_cancels_arrival_and_same_timestamp_rejoin_starts() {
    for observed_locally_first in [false, true] {
        let registry = InstanceDwellRegistry::new();
        registry.observe_friend(
            "usr_a",
            &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
        );
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[]));
        if observed_locally_first {
            registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
            assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
        }
        registry.observe_roster(&InstanceRosterSnapshot {
            departed_user_ids: vec!["usr_a".into()],
            ..entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)])
        });
        assert_eq!(registry.snapshot()[0].since_ms, Some(6_000));
    }
}

#[test]
fn self_reentry_to_the_same_instance_gets_a_new_arrival_context() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
    );
    registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
    registry.observe_roster(&entered_roster("wrld_a:1", 9_000, &[("usr_a", 10_000)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
}

#[test]
fn conflicting_previous_local_presence_cannot_seed_the_next_instance() {
    for publish_self_leave_first in [false, true] {
        let registry = InstanceDwellRegistry::new();
        let record = friend("usr_a", "online", "wrld_b:2");
        registry.observe_friend("usr_a", &place_from_record(&record, 1_000));
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
        registry.observe_friend("usr_a", &place_from_record(&record, 7_000));
        if publish_self_leave_first {
            registry.observe_roster(&roster("traveling", &[]));
        }
        registry.observe_roster(&entered_roster("wrld_b:2", 9_000, &[("usr_a", 10_000)]));
        assert_eq!(registry.snapshot()[0].since_ms, Some(10_000));
    }
}

#[test]
fn cold_start_roster_and_baseline_order_does_not_change_the_local_start() {
    for roster_first in [false, true] {
        let registry = InstanceDwellRegistry::new();
        let local = entered_roster("wrld_a:1", 1_000, &[("usr_a", 2_000)]);
        if roster_first {
            registry.observe_roster(&local);
        }
        registry.sync_friends(&places_from_records(
            &HashMap::from([("usr_a".into(), friend("usr_a", "online", "wrld_a:1"))]),
            5_000,
        ));
        registry.observe_roster(&local);
        assert_eq!(registry.snapshot()[0].since_ms, Some(2_000));
    }
}

#[test]
fn replayed_departures_cancel_arrival_starts_without_restarting_remote_time() {
    let registry = InstanceDwellRegistry::new();
    registry.observe_friend(
        "usr_a",
        &place_from_record(&friend("usr_a", "online", "wrld_a:1"), 1_000),
    );
    registry.observe_roster(&InstanceRosterSnapshot {
        replayed_departed_user_ids: vec!["usr_a".into()],
        ..entered_roster("wrld_a:1", 5_000, &[])
    });
    assert_eq!(registry.snapshot()[0].since_ms, Some(1_000));
    registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
    assert_eq!(registry.snapshot()[0].since_ms, Some(6_000));
}

#[test]
fn removing_a_friend_or_clearing_the_session_discards_arrival_starts() {
    for removal in 0..3 {
        let registry = InstanceDwellRegistry::new();
        let record = friend("usr_a", "online", "wrld_a:1");
        registry.observe_friend("usr_a", &place_from_record(&record, 1_000));
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[]));
        match removal {
            0 => {
                registry.forget_friend("usr_a");
            }
            1 => {
                registry.sync_friends(&places_from_records(&HashMap::new(), 5_100));
            }
            _ => {
                registry.clear();
                registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[]));
            }
        }
        registry.observe_friend("usr_a", &place_from_record(&record, 5_200));
        registry.observe_roster(&entered_roster("wrld_a:1", 5_000, &[("usr_a", 6_000)]));
        assert_eq!(registry.snapshot()[0].since_ms, Some(6_000));
    }
}
