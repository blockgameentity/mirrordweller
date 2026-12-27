use super::evidence::{Claim, Evidence, Source};
use super::model::Phase;
use super::reduce::reduce;
use super::view::dwell_place;
use crate::FriendPlace;
use vrcx_0_core::presence::Place;

const T: i64 = 1_800_000_000_000;

fn online(place: Place) -> Claim {
    Claim::Online {
        place,
        platform: "standalonewindows".into(),
    }
}

fn at(tag: &str) -> Claim {
    online(Place::Instance(tag.into()))
}

fn present(tag: &str, since_ms: Option<i64>) -> FriendPlace {
    FriendPlace::Present {
        location: tag.into(),
        since_ms,
    }
}

fn moved(from: &Phase, claim: Claim, now_ms: i64) -> Phase {
    reduce(from, &Evidence::new(Source::Ws, claim), now_ms).next
}

#[test]
fn a_friend_found_in_a_room_has_no_arrival_time_until_they_move() {
    let found = Phase::initial(&at("wrld_a:1"), T, false);
    assert_eq!(dwell_place(&found), present("wrld_a:1", None));
    let still = moved(&found, at("wrld_a:1"), T + 1_000);
    assert_eq!(dwell_place(&still), present("wrld_a:1", None));
    let arrived = moved(&still, at("wrld_b:2"), T + 2_000);
    assert_eq!(dwell_place(&arrived), present("wrld_b:2", Some(T + 2_000)));
}

#[test]
fn a_room_learned_late_is_not_an_arrival() {
    let found = Phase::initial(&online(Place::Unknown), T, false);
    let named = moved(&found, at("wrld_a:1"), T + 1_000);
    assert_eq!(dwell_place(&named), present("wrld_a:1", None));
}

#[test]
fn turning_back_to_the_room_they_were_found_in_keeps_the_arrival_unknown() {
    let found = Phase::initial(&at("wrld_a:1"), T, false);
    let travelling = Place::Traveling {
        to: Some("wrld_b:2".into()),
    };
    let leaving = moved(&found, online(travelling), T + 1_000);
    let back = moved(&leaving, at("wrld_a:1"), T + 2_000);
    assert_eq!(dwell_place(&back), present("wrld_a:1", None));
}
