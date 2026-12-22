//! The rows in memory and how changes are merged into them.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::model::Note;

const MAX_ROWS: usize = 2000;

pub(super) fn sort(rows: &mut Vec<Value>) {
    rows.sort_by(|a, b| {
        let (a, b) = (Note(a), Note(b));
        b.millis().cmp(&a.millis()).then_with(|| b.id().cmp(&a.id()))
    });
    rows.truncate(MAX_ROWS);
}

/// Keeps what arrived live while the database was being read.
pub(super) fn merge_loaded(loaded: Vec<Value>, live: &[Value]) -> Vec<Value> {
    let mut by_id: HashMap<String, Value> =
        loaded.into_iter().map(|row| (Note(&row).id(), row)).collect();
    let mut rows: Vec<Value> = live
        .iter()
        .map(|row| match by_id.remove(&Note(row).id()) {
            Some(mut old) => {
                overlay(&mut old, row);
                old
            }
            None => row.clone(),
        })
        .collect();
    rows.extend(by_id.into_values());
    sort(&mut rows);
    rows
}

fn overlay(base: &mut Value, patch: &Value) {
    if let (Some(base), Some(patch)) = (base.as_object_mut(), patch.as_object()) {
        for (key, value) in patch {
            base.insert(key.clone(), value.clone());
        }
    }
}

pub(super) fn upsert(rows: &mut Vec<Value>, notification: Value, defaults: Option<Value>) {
    let id = Note(&notification).id();
    if id.is_empty() {
        return;
    }
    let merged = match rows.iter().position(|row| Note(row).id() == id) {
        Some(index) => {
            let mut old = rows.remove(index);
            overlay(&mut old, &notification);
            old
        }
        None => {
            let mut new = defaults.filter(Value::is_object).unwrap_or_else(|| json!({}));
            overlay(&mut new, &notification);
            new
        }
    };
    rows.insert(0, merged);
    sort(rows);
}

fn each(rows: &mut [Value], ids: &[String], change: impl Fn(&mut Value)) {
    for row in rows {
        if ids.contains(&Note(row).id()) {
            change(row);
        }
    }
}

pub(super) fn mark_seen(rows: &mut [Value], ids: &[String]) {
    each(rows, ids, |row| row["seen"] = Value::Bool(true));
}

pub(super) fn expire(rows: &mut [Value], ids: &[String]) {
    let now = chrono::Utc::now().to_rfc3339();
    each(rows, ids, |row| {
        row["expiresAt"] = Value::String(now.clone());
        row["expired"] = Value::Bool(true);
        row["seen"] = Value::Bool(true);
    });
}

/// A later correction of a name that was not known yet.
pub(super) fn patch(rows: &mut [Value], id: &str, fields: &Value) {
    let ids = [id.to_owned()];
    each(rows, &ids, |row| {
        for key in ["displayName", "senderDisplayName", "senderUsername", "worldName", "displayLocation"] {
            let Some(value) = fields[key].as_str().filter(|v| !v.trim().is_empty()) else { continue };
            row[key] = Value::String(value.to_owned());
            if key == "worldName" || key == "displayLocation" {
                if !row["details"].is_object() {
                    row["details"] = json!({});
                }
                row["details"][key] = Value::String(value.to_owned());
            }
        }
    });
}
