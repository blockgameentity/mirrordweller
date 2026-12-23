use super::*;

#[test]
fn a_template_splits_where_its_markers_stand() {
    let parts = fill(
        "{world} got {name} now",
        &[("{name}", Part::Person), ("{world}", Part::Place("Pug".into()))],
    );
    assert_eq!(
        parts,
        [
            Part::Place("Pug".into()),
            Part::Words("got".into()),
            Part::Person,
            Part::Words("now".into())
        ]
    );
}

/// The sentence of an arrival at `location`, recorded with these names.
fn spoken_at(location: &str, world_name: &str, group_name: &str) -> String {
    let s = State::default();
    let row = Row {
        kind: Some(Kind::Gps),
        user_id: "usr_a".into(),
        location: location.into(),
        world_name: world_name.into(),
        group_name: group_name.into(),
        ..Row::default()
    };
    spoken(&parts(&s, &row), "Ann")
}

#[test]
fn no_kind_of_instance_shows_an_id() {
    let cases = [
        ("~region(eu)", "Public"),
        ("~hidden(usr_o)~region(use)~nonce(abc)", "Friends+"),
        ("~friends(usr_o)~region(jp)", "Friends"),
        ("~private(usr_o)~canRequestInvite~nonce(abc)", "Invite+"),
        ("~private(usr_o)~region(us)", "Invite"),
        ("~group(grp_1)~groupAccessType(members)~region(eu)", "Group"),
        ("~group(grp_1)~groupAccessType(plus)~ageGate", "Group+"),
        ("~group(grp_1)~groupAccessType(public)~ageGate~region(use)", "Group Public"),
    ];
    for (tags, access) in cases {
        let location = format!("wrld_d2ed:39047{tags}");
        // Neither an unknown world nor a group id stored as its name shows.
        for (world, group) in [("", ""), ("wrld_d2ed", "grp_1"), (location.as_str(), "")] {
            let said = spoken_at(&location, world, group);
            assert_eq!(said, format!("Ann joined a world {access} \u{b7} #39047"), "{location}");
        }
        let said = spoken_at(&location, "Just B Club", "Night Owls");
        assert_eq!(said, format!("Ann joined Just B Club {access} \u{b7} #39047 \u{b7} Night Owls"));
    }
}

#[test]
fn a_looked_up_world_names_the_row() {
    use crate::features::now::info::{Lookup, World};
    let mut s = State::default();
    let world = World { name: "The Black Cat".into(), ..World::default() };
    s.features.now.info.worlds.insert("wrld_d2ed".into(), Lookup::Ready(world));
    let row = Row { location: "wrld_d2ed:1".into(), ..Row::default() };
    assert_eq!(place(&s, &row, &row.location), "The Black Cat");
}
