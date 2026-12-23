use serde_json::json;

use super::*;
use crate::features::tools::catalog::status_load::count_bundles;

#[test]
fn rules_say_how_many_are_on() {
    let item = |on| Item { id: "a".into(), label: "A".into(), detail: String::new(), on };
    let mut status = Status { time_rules: vec![item(true), item(false)], ..Status::default() };
    let line = status.line("presence-schedule").unwrap();
    assert_eq!((line.text.as_str(), line.tone), ("1/2 rules · On", Tone::Active));
    status.time_rules[0].on = false;
    let line = status.line("presence-schedule").unwrap();
    assert_eq!((line.text.as_str(), line.tone), ("2 rules · Off", Tone::Neutral));
    assert!(status.line("presence-room-rules").is_none());
}

#[test]
fn a_time_rule_reads_its_window_and_days() {
    let item = time_rule(&json!({
        "id": "t", "enabled": false,
        "conditions": [{"type": "timeWindow", "start": "09:00", "end": "17:00", "days": [5, 1]}],
    }));
    assert_eq!(item.detail, "09:00 - 17:00 / Monday, Friday");
    assert!(!item.on);
    assert!(!item.label.is_empty());
}

#[test]
fn the_ignored_bundle_is_not_counted() {
    let body = json!({"data": [
        {"id": "inv_1", "templateId": "invt_x"},
        {"id": "inv_2", "templateId": "invt_08e50f24-8807-4ec2-a0f9-9e008371280b"},
    ]});
    assert_eq!(count_bundles(&body), 1);
}
