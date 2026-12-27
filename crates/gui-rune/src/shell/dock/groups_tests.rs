use serde_json::{Value, json};

use super::*;

fn shell(list: &[Value]) -> Shell {
    let group_instances = list.iter().filter_map(OpenInstance::read).map(Rc::new).collect();
    Shell { group_instances, groups_loaded: true, ..Shell::default() }
}

fn rows(sh: &Shell) -> Vec<Row> {
    Source { sh, collapsed: &sh.collapsed, query: "" }.rows()
}

#[test]
fn closed_gated_and_empty_instances_are_left_out_and_order_wins_over_name() {
    let mut sh = shell(&[
        json!({"groupId": "grp_b", "name": "Beta", "userCount": 3}),
        json!({"groupId": "grp_a", "name": "Alpha", "userCount": 1}),
        json!({"groupId": "grp_a", "name": "Alpha", "userCount": 0}),
        json!({"groupId": "grp_c", "userCount": 2, "closedAt": "2026-01-01"}),
        json!({"groupId": "grp_d", "userCount": 2, "location": "wrld_x:1~ageGate"}),
    ]);
    sh.prefs.show_age_gated = false;
    sh.prefs.hide_empty_instances = true;
    assert_eq!(visible(&sh).count(), 2);
    let ids = |sh: &Shell| by_group(sh).into_iter().map(|(id, _)| id).collect::<Vec<_>>();
    assert_eq!(ids(&sh), ["grp_a", "grp_b"]);
    sh.group_order = vec!["grp_b".to_owned()];
    assert_eq!(ids(&sh), ["grp_b", "grp_a"]);
}

#[test]
fn a_busy_group_lists_every_instance_liveliest_first() {
    let list: Vec<Value> = (0..9)
        .map(|users| {
            json!({
                "groupId": "grp_a", "userCount": users, "capacity": 8,
                "location": format!("wrld_x:{users}~group(grp_a)"),
            })
        })
        .collect();
    let mut sh = shell(&list);
    sh.prefs.hide_empty_instances = false;
    let users = |rows: &[Row]| {
        rows.iter()
            .filter_map(|row| match row {
                Row::Instance { instance, .. } => instance.users,
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(users(&rows(&sh)), [7, 6, 5, 4, 3, 2, 1, 0, 8], "the full one comes last");
}

#[test]
fn a_list_that_comes_before_the_shell_saw_the_new_account_stays() {
    let mut s = crate::state::State::default();
    crate::demo::fill(&mut s);
    let me = s.store.me().to_owned();
    crate::shell::slice::edit(&mut s, |sh| sh.account = "usr_before".to_owned());
    let payload = json!({
        "userId": me, "status": "ready",
        "instances": [{"groupId": "grp_a", "name": "Alpha", "userCount": 1}],
    });
    crate::shell::dock::groups_data::pushed(&mut s, &payload);
    assert!(!crate::shell::sync::settle_account(&mut s), "the account was settled first");
    let count = crate::shell::slice::read(&s, |sh| sh.group_instances.len());
    assert_eq!(count, 1);
}
