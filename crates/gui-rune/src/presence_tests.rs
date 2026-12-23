//! Tests moved out of `presence.rs` so both files stay inside the
//! 400-line cap.

use super::*;




#[test]
fn statuses_normalise_their_web_spellings() {
    assert_eq!(normalize_user_status(" JoinMe "), "join me");
    assert_eq!(normalize_user_status("AskMe"), "ask me");
    assert_eq!(normalize_user_status("offline:offline"), "offline");
    assert_eq!(normalize_user_status("OFFLINE something"), "offline");
    assert_eq!(normalize_user_status("Active"), "active");
    assert_eq!(normalize_user_status(""), "");
    assert_eq!(normalize_user_status("private:private"), "private:private");
}

#[test]
fn only_known_statuses_convert() {
    assert_eq!(status_from_value("active"), Some(Status::Active));
    assert_eq!(status_from_value("JOINME"), Some(Status::JoinMe));
    assert_eq!(status_from_value("nonsense"), None);
    assert_eq!(status_from_value(""), None);
    assert_eq!(Status::JoinMe.sort_rank(), 0);
    assert_eq!(Status::Offline.sort_rank(), 5);
}

#[test]
fn the_status_sort_orders_by_rank_and_ties_unknowns() {
    let mut statuses = vec!["offline", "busy", "active", "join me", "ask me"];
    statuses.sort_by(|a, b| sort_status(a, b).cmp(&0));
    assert_eq!(statuses, vec!["join me", "active", "ask me", "busy", "offline"]);
    // Unknown statuses compare equal, so a stable sort leaves them in place.
    assert_eq!(sort_status("nonsense", "active"), 0);
    assert_eq!(sort_status("active", "nonsense"), 0);
    assert_eq!(sort_status("active", "active"), 0);
    // Aliases sort where their canonical form does.
    assert_eq!(sort_status("JOINME", "active"), -1);
}

