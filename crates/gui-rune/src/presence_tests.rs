//! Tests moved out of `presence.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

fn friend(status: &str, presence: Option<Value>) -> Value {
    let mut value = json!({ "status": status });
    if let Some(presence) = presence {
        value["$presence"] = presence;
    }
    value
}

fn online(location: &str, traveling_to: Option<&str>) -> Value {
    let mut presence = json!({
        "kind": "online",
        "place": { "location": { "tag": location } },
        "platform": "standalonewindows",
        "onlineSinceMs": 1_000
    });
    if let Some(traveling) = traveling_to {
        presence["place"]["travelingTo"] = json!({ "tag": traveling });
    }
    presence
}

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
    // The class names and ranks are the web values.
    assert_eq!(Status::Active.indicator_class(), "user-status-indicator online");
    assert_eq!(
        Status::Offline.solid_dot_class(),
        "user-status-indicator offline bg-[var(--status-offline)]"
    );
    assert_eq!(Status::JoinMe.sort_rank(), 0);
    assert_eq!(Status::Offline.sort_rank(), 5);
    assert_eq!(Status::Busy.label_fallback(), "Do Not Disturb");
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

#[test]
fn presence_sections_follow_the_view_kind() {
    let online_view = parse_presence(&online("wrld_1:2", None)).expect("parsed");
    assert_eq!(online_view.section(), Bucket::Online);
    assert!(online_view.place().is_some());

    let active = parse_presence(&json!({ "kind": "active", "platform": "x" })).expect("parsed");
    assert_eq!(active.section(), Bucket::Active);
    assert!(active.place().is_none());

    let offline = parse_presence(&json!({ "kind": "offline" })).expect("parsed");
    assert_eq!(offline.section(), Bucket::Offline);
    assert_eq!(offline.place(), None);
    assert_eq!(Bucket::Offline.key(), "offline");
}

#[test]
fn malformed_presence_is_none() {
    assert!(parse_presence(&json!({})).is_none());
    assert!(parse_presence(&json!({ "kind": "weird" })).is_none());
    assert!(parse_presence(&json!({ "kind": "online" })).is_none());
    assert!(parse_presence(&json!(42)).is_none());
    assert!(presence_of(&json!({})).is_none());
    assert!(presence_of(&json!({ "$presence": "nope" })).is_none());
}

#[test]
fn online_time_counts_from_the_since_stamp() {
    let view = parse_presence(&online("wrld_1:2", None)).expect("parsed");
    assert_eq!(view.online_for_ms(5_000), 4_000);
    assert_eq!(view.online_for_ms(1_000), 0);
    // A future stamp yields zero, not a negative duration.
    assert_eq!(view.online_for_ms(500), 0);
    // An absent stamp yields zero.
    let no_since = json!({ "kind": "online", "place": { "location": { "tag": "wrld_1:2" } } });
    assert_eq!(parse_presence(&no_since).expect("parsed").online_for_ms(5_000), 0);
    // Active and offline never report a duration.
    assert_eq!(
        parse_presence(&json!({ "kind": "active" })).expect("parsed").online_for_ms(5_000),
        0
    );
}

#[test]
fn location_tags_cover_private_traveling_and_instances() {
    let public = parse_presence(&online("wrld_1:2~region(us)", None)).expect("parsed");
    assert_eq!(public.location_tag(false, false), "wrld_1:2~region(us)");
    assert_eq!(public.location_tag(false, true), "wrld_1:2~region(us)");

    let private = parse_presence(&online("private", None)).expect("parsed");
    assert_eq!(private.location_tag(false, false), "private");
    assert_eq!(private.location_tag(false, true), "");

    let traveling = parse_presence(&online("traveling", Some("wrld_9:1"))).expect("parsed");
    assert_eq!(traveling.location_tag(true, false), "wrld_9:1");
    assert_eq!(traveling.location_tag(false, false), "traveling");
    assert_eq!(traveling.location_tag(true, true), "wrld_9:1");
    assert_eq!(traveling.traveling_tag(), "wrld_9:1");

    // Traveling with nowhere to go still reads as traveling.
    let nowhere = parse_presence(&online("traveling", None)).expect("parsed");
    assert_eq!(nowhere.location_tag(true, false), "traveling");
    assert_eq!(nowhere.traveling_tag(), "");

    // A world with no instance cannot satisfy `requireInstance`.
    let world_only = parse_presence(&online("wrld_1", None)).expect("parsed");
    assert_eq!(world_only.location_tag(false, false), "wrld_1");
    assert_eq!(world_only.location_tag(false, true), "");

    // Offline reads as offline, or nothing when an instance is required.
    let offline = parse_presence(&json!({ "kind": "offline" })).expect("parsed");
    assert_eq!(offline.location_tag(false, false), "offline");
    assert_eq!(offline.location_tag(false, true), "");
}

#[test]
fn live_instance_tags_need_an_online_view() {
    let online_view = parse_presence(&online("wrld_1:2", None)).expect("parsed");
    assert_eq!(online_view.live_instance_tag(false), "wrld_1:2");
    let active = parse_presence(&json!({ "kind": "active" })).expect("parsed");
    assert_eq!(active.live_instance_tag(true), "");
    let offline = parse_presence(&json!({ "kind": "offline" })).expect("parsed");
    assert_eq!(offline.live_instance_tag(true), "");
}

#[test]
fn status_keys_fold_the_view_into_a_status() {
    let online_view = parse_presence(&online("wrld_1:2", None)).expect("parsed");
    assert_eq!(online_view.status_key(Some(Status::Active)), "active");
    assert_eq!(online_view.status_key(Some(Status::JoinMe)), "join me");
    assert_eq!(online_view.status_key(Some(Status::Busy)), "busy");
    assert_eq!(online_view.status_key(Some(Status::Offline)), "offline");
    assert_eq!(online_view.status_key(None), "offline");

    let active = parse_presence(&json!({ "kind": "active" })).expect("parsed");
    assert_eq!(active.status_key(Some(Status::JoinMe)), "join me");
    assert_eq!(active.status_key(Some(Status::Active)), "state-active");

    let offline = parse_presence(&json!({ "kind": "offline" })).expect("parsed");
    assert_eq!(offline.status_key(Some(Status::Active)), "offline");
}

#[test]
fn dot_classes_are_solid_hollow_or_empty() {
    let online_view = parse_presence(&online("wrld_1:2", None)).expect("parsed");
    assert_eq!(
        online_view.dot_class(Some(Status::Active)),
        "user-status-indicator online bg-[var(--status-online)]"
    );
    assert_eq!(online_view.dot_class(Some(Status::Offline)), "");
    assert_eq!(online_view.dot_class(None), "");

    let active = parse_presence(&json!({ "kind": "active" })).expect("parsed");
    assert!(active.dot_class(Some(Status::Busy)).contains("bg-background"));
    assert!(active.dot_class(Some(Status::Busy)).contains("--status-busy"));
    // An active view with no status draws the online outline.
    assert!(active.dot_class(None).contains("--status-online"));

    let offline = parse_presence(&json!({ "kind": "offline" })).expect("parsed");
    assert_eq!(offline.dot_class(None), Status::Offline.solid_dot_class());
    let pending = parse_presence(&json!({
        "kind": "pendingOffline",
        "place": { "location": { "tag": "wrld_1:2" } },
        "target": "offline",
        "deadlineMs": 10
    }))
    .expect("parsed");
    assert_eq!(pending.section(), Bucket::Online);
    assert_eq!(pending.dot_class(Some(Status::Active)), Status::Offline.solid_dot_class());
    match pending {
        View::PendingOffline { target, deadline_ms, .. } => {
            assert_eq!(target, Target::Offline);
            assert_eq!(deadline_ms, 10);
        }
        other => panic!("expected pendingOffline, got {other:?}"),
    }
}

#[test]
fn a_friend_without_presence_falls_back_to_the_status() {
    let plain = friend("active", None);
    assert_eq!(
        user_status_dot_class(Some(&plain)),
        Status::Active.solid_dot_class()
    );
    assert_eq!(resolve_user_presence_status(Some(&plain)), "active");
    // An unknown status draws nothing.
    let unknown = friend("nonsense", None);
    assert_eq!(user_status_dot_class(Some(&unknown)), "");
    assert_eq!(resolve_user_presence_status(Some(&unknown)), "nonsense");
    // A non-object has no status at all.
    assert_eq!(user_status_dot_class(None), "");
    assert_eq!(user_status_dot_class(Some(&json!(42))), "");
    assert_eq!(resolve_user_presence_status(None), "");
}

#[test]
fn indicator_classes_include_the_extra_class() {
    let active = friend("active", None);
    assert_eq!(
        status_indicator_class(Some(&active), false, ""),
        "x-user-status online"
    );
    assert_eq!(
        status_indicator_class(Some(&active), false, "size-3"),
        "x-user-status online size-3"
    );
    // Offline only draws when asked to.
    let offline = friend("offline", None);
    assert_eq!(status_indicator_class(Some(&offline), false, ""), "");
    assert_eq!(
        status_indicator_class(Some(&offline), true, ""),
        "x-user-status offline"
    );
    // A busy user is still busy.
    assert_eq!(
        status_indicator_class(Some(&friend("busy", None)), false, ""),
        "x-user-status busy"
    );
    assert_eq!(status_indicator_class(None, true, ""), "");
}

#[test]
fn sort_ranks_put_active_users_first() {
    assert_eq!(status_sort_rank(Some(&friend("joinme", None))), 0);
    assert_eq!(status_sort_rank(Some(&friend("active", None))), 1);
    assert_eq!(status_sort_rank(Some(&friend("ask me", None))), 2);
    assert_eq!(status_sort_rank(Some(&friend("busy", None))), 3);
    assert_eq!(status_sort_rank(Some(&friend("offline", None))), 5);
    // Unknown and empty both land at 4.
    assert_eq!(status_sort_rank(Some(&friend("nonsense", None))), 4);
    assert_eq!(status_sort_rank(Some(&json!({}))), 4);
    assert_eq!(status_sort_rank(None), 4);
}

#[test]
fn labels_prefer_a_translation() {
    let active = friend("active", None);
    assert_eq!(
        status_label(Some(&active), |key| Some(format!("<{key}>"))),
        "<dialog.user.status.online>"
    );
    assert_eq!(status_label(Some(&active), |_| None), "Online");
    assert_eq!(
        status_label(Some(&friend("busy", None)), |_| None),
        "Do Not Disturb"
    );
    // An active presence with an online status reads as Active, not Online.
    let active_view = friend("active", Some(json!({ "kind": "active", "platform": "x" })));
    assert_eq!(status_label(Some(&active_view), |_| None), "Active");
    // An empty translator result falls back too.
    assert_eq!(status_label(Some(&active), |_| Some(String::new())), "Online");
    // Nothing known yields nothing.
    assert_eq!(status_label(None, |_| None), "");
    assert_eq!(status_label(Some(&json!({})), |_| None), "");
}

#[test]
fn the_feed_status_badge_resolves_every_known_status() {
    // The four presence statuses carry their label and their solid dot.
    for (status, label) in [
        ("active", "Online"),
        ("joinme", "Join Me"),
        ("askme", "Ask Me"),
        ("busy", "Busy"),
    ] {
        let (meta_label, dot) = feed_status_meta(status);
        assert_eq!(meta_label, label, "{status}");
        assert!(dot.contains("user-status-indicator"), "{status}");
        assert_eq!(feed_status_label(status), label, "{status}");
    }
    // The status spellings are normalised before the lookup.
    assert_eq!(feed_status_meta(" join me ").0, "Join Me");
    assert_eq!(feed_status_meta("JOINME").0, "Join Me");
}

#[test]
fn an_unknown_status_draws_no_dot() {
    // `Offline` is a known status and gets its dot; anything else does not.
    let (label, dot) = feed_status_meta("offline");
    assert_eq!(label, "Offline");
    assert!(dot.contains("status-offline"));
    // An unknown value keeps its own normalised text, with no dot.
    let (label, dot) = feed_status_meta("custom text");
    assert_eq!(label, "custom text");
    assert_eq!(dot, "");
    assert_eq!(feed_status_label("custom text"), "custom text");
    // An empty value names itself `Offline` without a dot.
    assert_eq!(feed_status_meta("").0, "Offline");
    assert_eq!(feed_status_meta("").1, "");
    assert_eq!(feed_status_label(""), "Offline");
    assert_eq!(feed_status_label("   "), "Offline");
}
