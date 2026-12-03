//! Tests for the feed search box's candidate list.

use super::*;

fn roster() -> Vec<Candidate> {
    vec![
        Candidate { user_id: "usr_a".to_owned(), display_name: "Ada".to_owned() },
        Candidate { user_id: "usr_b".to_owned(), display_name: "Bob".to_owned() },
        Candidate { user_id: "usr_c".to_owned(), display_name: "Ada Two".to_owned() },
        Candidate { user_id: "usr_d".to_owned(), display_name: String::new() },
    ]
}

#[test]
fn the_selection_comes_first_then_the_roster() {
    let roster = roster();
    // With no query every named friend is a candidate, in roster order.
    assert_eq!(
        candidates(&roster, &[], ""),
        vec!["usr_a".to_owned(), "usr_b".to_owned(), "usr_c".to_owned()]
    );
    // A selection keeps its own order and is not repeated below.
    let scoped = vec!["usr_c".to_owned(), "usr_a".to_owned()];
    assert_eq!(
        candidates(&roster, &scoped, ""),
        vec!["usr_c".to_owned(), "usr_a".to_owned(), "usr_b".to_owned()]
    );
}

#[test]
fn the_query_matches_the_display_name_case_insensitively() {
    let roster = roster();
    assert_eq!(
        candidates(&roster, &[], "ada"),
        vec!["usr_a".to_owned(), "usr_c".to_owned()]
    );
    // A selection that no longer matches drops out of the list first.
    let scoped = vec!["usr_b".to_owned()];
    assert_eq!(candidates(&roster, &scoped, "ada"), vec!["usr_a".to_owned(), "usr_c".to_owned()]);
    // Surrounding whitespace is trimmed before matching.
    assert_eq!(candidates(&roster, &[], "  bob "), vec!["usr_b".to_owned()]);
}

#[test]
fn a_friend_without_a_name_never_matches() {
    let roster = roster();
    assert!(candidates(&roster, &[], "usr_d").is_empty());
    // An id that is not in the roster never enters the selection at the top,
    // though the roster's own matches still follow it.
    assert_eq!(
        candidates(&roster, &["usr_zzz".to_owned()], "ada"),
        vec!["usr_a".to_owned(), "usr_c".to_owned()]
    );
}

#[test]
fn the_list_stops_at_the_candidate_cap() {
    let roster: Vec<Candidate> = (0..80)
        .map(|index| Candidate {
            user_id: format!("usr_{index}"),
            display_name: format!("Friend {index}"),
        })
        .collect();
    assert_eq!(candidates(&roster, &[], "").len(), MAX_FRIEND_CANDIDATES);
}

#[test]
fn a_chip_falls_back_to_the_user_id() {
    let roster = roster();
    assert_eq!(resolve_name(&roster, "usr_a"), "Ada");
    assert_eq!(resolve_name(&roster, "usr_zzz"), "usr_zzz");
    // A friend with an empty name falls back too.
    assert_eq!(resolve_name(&roster, "usr_d"), "usr_d");
}

#[test]
fn the_box_and_dropdown_build() {
    let p = crate::theme::palette(true);
    let roster = roster();
    let mut state = crate::State::default();
    let _ = box_(&state, &p, &roster, &["usr_a".to_owned()], |s, ids| {
        s.feed_scope = ids.to_vec();
    });
    assert!(dropdown(&state, &p, &roster, &[], |_, _| {}).is_none());
    state.feed_search_open = true;
    assert!(dropdown(&state, &p, &roster, &[], |_, _| {}).is_some());
    // An empty candidate list shows the no-friends message.
    state.feed_search.text = "nobody".to_owned();
    let _ = dropdown(&state, &p, &roster, &[], |_, _| {});
    // The spinner replaces the magnifier while searching.
    state.feed_searching = true;
    let _ = box_(&state, &p, &roster, &[], |_, _| {});
}
