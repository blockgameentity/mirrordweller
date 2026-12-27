//! The audit log: reading it, what a row says and the CSV export.

use std::collections::{BTreeSet, HashSet};

use rune::TextEdit;
use rune_kit::SortDir;
use serde_json::{Value, json};

use crate::features::groups::host::{self, first, str_of};
use crate::features::now::info;
use crate::state::State;
use crate::store::Load;

const PAGE: usize = 100;
const MAX_PAGES: usize = 50;

/// The columns of the CSV export, as they are named in the data.
pub const COLUMNS: [(&str, &str); 5] = [
    ("created_at", "dialog.group_member_moderation.created_at"),
    ("eventType", "dialog.group_member_moderation.type"),
    ("actorDisplayName", "dialog.group_member_moderation.display_name"),
    ("description", "dialog.group_member_moderation.description"),
    ("data", "dialog.group_member_moderation.data"),
];

#[derive(Debug, Clone, Default)]
pub struct Logs {
    pub load: Load,
    pub generation: u64,
    pub rows: Vec<Value>,
    /// Every event type the group can log.
    pub types: Vec<String>,
    pub chosen: BTreeSet<String>,
    pub search: TextEdit,
    pub export_open: bool,
    /// Columns left out of the export.
    pub skipped: BTreeSet<&'static str>,
}

pub fn load(s: &mut State) {
    let moderate = &mut s.features.groups.moderate;
    moderate.logs.generation += 1;
    moderate.logs.load = Load::Loading;
    let group = moderate.group_id.clone();
    let chosen: Vec<&str> = moderate.logs.chosen.iter().map(String::as_str).collect();
    let chosen = chosen.join(",");
    let (wanted, generation) = (moderate.logs.generation, moderate.generation);
    if moderate.logs.types.is_empty() {
        let input = json!({ "groupId": group });
        s.backend.call(
            "group_audit_log_types",
            move |host| async move {
                let response = host.groups().audit_log_types(host::input(input)?).await;
                host::unwrap(response)
            },
            move |s, result: Result<Value, String>, _| {
                let moderate = &mut s.features.groups.moderate;
                if moderate.generation == generation {
                    moderate.logs.types = result.map(|body| host::strings(&body)).unwrap_or_default();
                }
            },
        );
    }
    s.backend.call(
        "group_logs",
        move |host| async move {
            let mut rows = Vec::new();
            let mut seen = HashSet::new();
            for page in 0..MAX_PAGES {
                let input = json!({ "groupId": group, "n": PAGE, "offset": page * PAGE, "eventTypes": chosen });
                let response = host.groups().logs(host::input(input)?).await;
                let body = host::unwrap(response)?;
                let more = body["hasNext"] == true;
                for row in host::list(body, "results") {
                    let id = str_of(&row, "id").to_owned();
                    if id.is_empty() || seen.insert(id) {
                        rows.push(row);
                    }
                }
                if !more {
                    break;
                }
            }
            Ok::<_, String>(rows)
        },
        move |s, result: Result<Vec<Value>, String>, _| {
            let moderate = &mut s.features.groups.moderate;
            if moderate.generation != generation || moderate.logs.generation != wanted {
                return;
            }
            match result {
                Ok(rows) => {
                    moderate.logs.rows = rows;
                    moderate.logs.load = Load::Ready;
                    let targets: Vec<String> = moderate
                        .logs
                        .rows
                        .iter()
                        .map(|row| str_of(row, "targetId"))
                        .filter(|target| target.starts_with("wrld_"))
                        .map(str::to_owned)
                        .collect();
                    info::want_worlds(s, targets.iter().map(String::as_str));
                }
                Err(error) => moderate.logs.load = Load::Failed(error),
            }
        },
    );
}

pub fn created(row: &Value) -> &str {
    first(row, &["created_at", "createdAt"])
}

/// "group.member.role.assign" reads "Role given". One nobody has named yet keeps VRChat's
/// words: "group.banner.swap" reads "Banner swap".
#[must_use]
pub fn type_name(event: &str) -> String {
    let rest = event.split_once('.').map_or(event, |(_, rest)| rest);
    let plain = rest.replace(['.', '-', '_'], " ");
    let words = plain.split_whitespace().collect::<Vec<_>>();
    if let Some(known) = crate::i18n::known(&format!("ui.group_log.{}", words.join("_"))) {
        return known;
    }
    let words = words.join(" ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |initial| initial.to_uppercase().chain(letters).collect())
}

fn short(value: Option<&Value>) -> String {
    let text = match value {
        None => return "\u{2014}".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => {
            let mut shown: Vec<String> = items.iter().take(5).map(|item| short(Some(item))).collect();
            if items.len() > 5 {
                shown.push(crate::i18n::t("ui.people.and_more", "and {count} more").replace("{count}", &(items.len() - 5).to_string()));
            }
            shown.join(", ")
        }
        Some(other) => other.to_string(),
    };
    match text.char_indices().nth(80) {
        Some((at, _)) => format!("{}\u{2026}", &text[..at]),
        None => text,
    }
}

/// Changes read "field: old → new"; anything else stays JSON.
#[must_use]
pub fn data_lines(data: &Value) -> String {
    match data {
        Value::Null => String::new(),
        Value::Object(map) if map.is_empty() => String::new(),
        Value::Object(map)
            if map.values().all(|it| it.get("old").is_some() || it.get("new").is_some()) =>
        {
            map.iter()
                .map(|(field, change)| {
                    format!("{field}: {} \u{2192} {}", short(change.get("old")), short(change.get("new")))
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        other => other.to_string(),
    }
}

/// The rows the description search leaves, in the chosen order.
#[must_use]
pub fn visible<'a>(logs: &'a Logs, sort: Option<(&str, SortDir)>) -> Vec<&'a Value> {
    let needle = logs.search.text.trim().to_lowercase();
    let mut rows: Vec<&Value> = logs
        .rows
        .iter()
        .filter(|row| needle.is_empty() || str_of(row, "description").to_lowercase().contains(&needle))
        .collect();
    if let Some((column, dir)) = sort {
        rows.sort_by(|a, b| {
            let order = match column {
                "created" => created(a).cmp(created(b)),
                "type" => str_of(a, "eventType").cmp(str_of(b, "eventType")),
                _ => actor(a).to_lowercase().cmp(&actor(b).to_lowercase()),
            };
            if dir == SortDir::Descending { order.reverse() } else { order }
        });
    }
    rows
}

/// Who did it, by name where VRChat gives one.
#[must_use]
pub fn actor(row: &Value) -> String {
    first(row, &["actorDisplayName", "actorId"]).to_owned()
}

fn quoted(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// The export of `rows` with the columns not skipped.
#[must_use]
pub fn csv(rows: &[&Value], skipped: &BTreeSet<&'static str>) -> String {
    let columns: Vec<&str> =
        COLUMNS.iter().map(|it| it.0).filter(|key| !skipped.contains(key)).collect();
    let mut lines = vec![columns.join(",")];
    for row in rows {
        let cells: Vec<String> = columns
            .iter()
            .map(|key| {
                let value = match *key {
                    "created_at" => return quoted(created(row)),
                    key => &row[key],
                };
                match value {
                    Value::Null => String::new(),
                    Value::String(text) if *key != "data" => quoted(text),
                    other => quoted(&other.to_string()),
                }
            })
            .collect();
        lines.push(cells.join(","));
    }
    lines.join("\n")
}
