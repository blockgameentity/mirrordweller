//! The rank tables, checked against the numbers the source declares.

use super::*;

#[test]
fn a_value_below_the_first_bound_is_excellent_and_past_the_last_is_very_poor() {
    assert_eq!(rank_of(Platform::Pc, "totalPolygons", 0.0), Rank::Excellent);
    assert_eq!(rank_of(Platform::Pc, "totalPolygons", 32000.0), Rank::Excellent);
    assert_eq!(rank_of(Platform::Pc, "totalPolygons", 32001.0), Rank::Good);
    // Polygons share one bound for the last three ranks, so anything above it
    // is `VeryPoor`.
    assert_eq!(rank_of(Platform::Pc, "totalPolygons", 99999.0), Rank::VeryPoor);
}

#[test]
fn an_absent_stat_imposes_no_bound_and_a_mobile_platform_swaps_the_table() {
    assert_eq!(rank_of(Platform::Pc, "noSuchStat", 1e9), Rank::Excellent);
    assert_eq!(rank_of(Platform::Android, "totalPolygons", 8000.0), Rank::Good);
    assert_eq!(rank_of(Platform::Ios, "totalPolygons", 8000.0), Rank::Good);
    assert!(is_removed_on_mobile("lightCount"));
    assert!(!is_removed_on_mobile("totalPolygons"));
}

#[test]
fn the_denominator_is_the_poor_maximum_not_the_upload_limit() {
    assert_eq!(denominator(Platform::Pc, "totalPolygons"), Some(70000.0));
    assert_eq!(denominator(Platform::Pc, "boneCount"), Some(400.0));
    assert_eq!(denominator(Platform::Android, "boneCount"), Some(150.0));
    assert_eq!(denominator(Platform::Pc, "noSuchStat"), None);
}

#[test]
fn ranks_round_trip_through_their_vrchat_names() {
    for rank in Rank::ALL {
        assert_eq!(Rank::parse(rank.name()), Some(rank));
        assert_eq!(rank.index(), Rank::ALL.iter().position(|r| *r == rank).unwrap());
    }
    assert_eq!(Rank::parse("perfect"), None);
    assert_eq!(Rank::parse(""), None);
}

