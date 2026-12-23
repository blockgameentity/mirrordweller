//! What the user sees of each dialog's rules.

use serde_json::{Value, json};

use super::presence_model as rules;
use super::{purchases_model as money, reply};

fn types(rule: &Value) -> Vec<&str> {
    rule["conditions"].as_array().into_iter().flatten().filter_map(|c| c["type"].as_str()).collect()
}

#[test]
fn a_room_rule_keeps_its_conditions_in_step_with_the_preset() {
    let mut rule = rules::new_context_rule("Room", 1, 1);
    assert_eq!(types(&rule), ["isGameRunning", "isAlone", "instanceTypeIn"]);
    rule["preset"] = "inSelectedGroupInstances".into();
    rules::toggle(&mut rule, "selectedInstanceTypes", "groupPlus");
    rules::rebuild(&mut rule);
    // Only group rooms remain once the rule is about group rooms.
    assert_eq!(rule["selectedInstanceTypes"], json!(["groupPlus"]));
    assert_eq!(types(&rule), ["isGameRunning", "instanceGroupIn", "instanceTypeIn"]);
}

#[test]
fn a_hand_written_rule_keeps_its_own_conditions() {
    let mut rule = json!({ "preset": "custom", "conditions": [{ "type": "mine" }], "extra": 1 });
    rules::rebuild(&mut rule);
    assert_eq!(types(&rule), ["mine"]);
    assert_eq!(rule["extra"], 1);
}

#[test]
fn days_and_the_game_switch_edit_the_conditions() {
    let mut rule = rules::new_time_rule("Night", 1, 1);
    rules::toggle_day(&mut rule, 5);
    rules::toggle_day(&mut rule, 2);
    rules::set_only_in_game(&mut rule, true);
    assert_eq!(rules::days(&rule), [2, 5]);
    assert!(rules::only_in_game(&rule));
    assert_eq!(types(&rule), ["isGameRunning", "timeWindow"]);
    rules::set_only_in_game(&mut rule, false);
    assert!(!rules::only_in_game(&rule));
}

#[test]
fn only_a_whole_time_is_saved() {
    assert_eq!(rules::clock(" 7:05 ").as_deref(), Some("07:05"));
    for bad in ["7", "7:5", "24:00", "12:60", "+1:00", ""] {
        assert_eq!(rules::clock(bad), None, "{bad}");
    }
}

#[test]
fn an_old_boolean_setting_means_all_favorites() {
    assert_eq!(reply::mode("true"), reply::ALL);
    assert_eq!(reply::mode("false"), reply::OFF);
    assert_eq!(reply::list("[\"a\",\"b\"]"), ["a", "b"]);
    assert!(reply::list("not json").is_empty());
}

#[test]
fn invite_messages_are_listed_by_slot() {
    let body = json!({ "messages": [{ "slot": "2", "message": "b" }, { "slot": 0, "text": "a" }] });
    assert_eq!(reply::messages(&body), [(0, "a".to_owned()), (2, "b".to_owned())]);
}

#[test]
fn credits_are_grouped() {
    assert_eq!(money::credits(5), "5V");
    assert_eq!(money::credits(-1_234_567), "-1,234,567V");
}

#[test]
fn only_the_users_own_purchases_show_newest_first() {
    let row = |buyer: &str, name: &str, date: &str| {
        json!({ "buyerId": buyer, "listingDisplayName": name, "purchaseDate": date })
    };
    let rows = [
        row("me", "old", "2025-01-01T00:00:00Z"),
        row("other", "theirs", "2026-01-01T00:00:00Z"),
        row("me", "new", "2026-01-01T00:00:00Z"),
    ];
    let names: Vec<String> = money::purchases(&rows, "me").into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["new", "old"]);
}

#[test]
fn a_finished_save_keeps_what_was_typed_meanwhile() {
    use vrcx_0_host_desktop::auto_launch::{AppLauncherEntryKind, AppLauncherPickedTarget};

    let entry = super::launcher_model::fresh(
        "a".into(),
        AppLauncherPickedTarget {
            kind: AppLauncherEntryKind::LocalApp,
            name: "Old".into(),
            target: "/bin/old".into(),
            process_name: None,
            working_directory: None,
        },
    );
    let mut draft = super::launcher::Draft::new(entry.clone());
    draft.args = rune::TextEdit::new("--typed-later");
    let mut saved = entry;
    saved.name = "Renamed".into();
    draft.adopt(saved);
    assert_eq!(draft.name.text, "Renamed");
    assert_eq!(draft.args.text, "--typed-later");
}

#[test]
fn every_friend_can_be_found_by_name() {
    let people: Vec<_> = (0..200)
        .map(|n| super::export_model::Person {
            id: format!("usr_{n}"),
            name: format!("Friend {n}"),
            status: String::new(),
        })
        .collect();
    assert_eq!(super::presence_friends::matching(&people, "").len(), 200);
    let found = super::presence_friends::matching(&people, " friend 199 ");
    assert_eq!(found, [("usr_199".to_owned(), "Friend 199".to_owned())]);
}

#[test]
fn a_friends_own_memo_stands_in_for_a_missing_local_one() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let friend = s.store.roster.friends.values_mut().next().expect("a demo friend");
    std::sync::Arc::make_mut(&mut friend.extra).insert("memo".into(), "from the friend list".into());
    let id = friend.id.clone();
    let rows = super::notes::differences(&s, &std::collections::HashMap::new());
    let row = rows.iter().find(|row| row.id == id).expect("listed");
    assert_eq!(row.memo.text, "from the friend list");
}
