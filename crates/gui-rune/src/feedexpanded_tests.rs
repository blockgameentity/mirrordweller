//! Tests for the feed's expanded rows.

use super::*;

fn palette() -> Palette {
    crate::theme::palette(true)
}

#[test]
fn only_the_four_diff_types_have_a_body() {
    let p = palette();
    let mut value = Expanded::default();
    assert!(!value.has_body());
    assert!(expanded_row(&p, &value).is_none());
    for kind in ["GPS", "Status", "Avatar", "Bio"] {
        value.kind = kind.to_owned();
        assert!(value.has_body(), "{kind}");
        assert!(expanded_row(&p, &value).is_some(), "{kind}");
    }
    value.kind = "notification".to_owned();
    assert!(expanded_row(&p, &value).is_none());
}

#[test]
fn a_caption_appends_its_detail_only_when_there_is_one() {
    assert_eq!(caption("Previous", ""), "Previous");
    assert_eq!(caption("Previous", "5m"), "Previous · 5m");
}

#[test]
fn the_location_falls_back_to_the_previous_one() {
    assert_eq!(display_location("wrld_a:1", "wrld_b:2"), "wrld_b:2");
    assert_eq!(display_location("wrld_a:1", ""), "wrld_a:1");
    assert_eq!(display_location("", ""), "");
}

#[test]
fn the_bio_variant_diffs_the_two_texts() {
    let value = Expanded {
        kind: "Bio".to_owned(),
        previous_bio: "hello old world".to_owned(),
        bio: "hello new world".to_owned(),
        ..Expanded::default()
    };
    let html = bio_diff(&value);
    assert!(html.contains("line-through"), "{html}");
    assert!(html.contains("bg-primary/10"), "{html}");
    assert!(html.contains("hello"), "{html}");
}

#[test]
fn the_state_hands_over_its_open_expanded_row() {
    let p = palette();
    let mut state = crate::State::default();
    assert!(for_state(&state, &p).is_none());
    state.feed_expanded = Some(Expanded {
        kind: "Status".to_owned(),
        previous_status: "active".to_owned(),
        status: "busy".to_owned(),
        ..Expanded::default()
    });
    assert!(for_state(&state, &p).is_some());
}

#[test]
fn every_variant_builds_with_and_without_its_optional_parts() {
    let p = palette();
    // GPS with and without a stay, and with and without world/group names.
    let _ = expanded_row(
        &p,
        &Expanded {
            kind: "GPS".to_owned(),
            previous_location: "wrld_a:1".to_owned(),
            stayed_ms: 300_000,
            location: "wrld_b:2".to_owned(),
            world_name: "Beta".to_owned(),
            group_name: "Group".to_owned(),
            ..Expanded::default()
        },
    );
    let _ = expanded_row(&p, &Expanded { kind: "GPS".to_owned(), ..Expanded::default() });
    // Avatar: only the images that exist draw a column.
    let _ = expanded_row(&p, &Expanded { kind: "Avatar".to_owned(), ..Expanded::default() });
    let _ = expanded_row(
        &p,
        &Expanded {
            kind: "Avatar".to_owned(),
            previous_avatar_name: "Old".to_owned(),
            current_avatar_name: "New".to_owned(),
            previous_avatar_image: "https://example/old.png".to_owned(),
            current_avatar_image: "https://example/new.png".to_owned(),
            ..Expanded::default()
        },
    );
    let _ = expanded_row(&p, &Expanded { kind: "Status".to_owned(), ..Expanded::default() });
    let _ = expanded_row(&p, &Expanded { kind: "Bio".to_owned(), ..Expanded::default() });
}
