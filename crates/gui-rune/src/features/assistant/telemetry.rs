//! What is reported when a tool call or a turn fails. Arguments are reduced to
//! their shape first: nothing the user or the model wrote leaves the machine.

use regex::Regex;
use serde_json::{json, Value};

use crate::backend::Backend;

const SAFE_KEYS: &[&str] = &[
    "access", "bucket", "groupBy", "group_by", "mode", "order", "period", "scope", "sort",
    "timeBound", "timeWindow", "time_bound", "time_window", "type",
];
const TIME_KEYS: &[&str] = &["period", "timeBound", "timeWindow", "time_bound", "time_window"];
const TIME_WORDS: &[&str] = &[
    "a", "ago", "all", "and", "couple", "current", "d", "day", "days", "entire", "ever", "few",
    "for", "from", "h", "history", "hour", "hours", "in", "last", "lately", "m", "minute",
    "minutes", "mo", "month", "months", "next", "now", "of", "one", "past", "previous", "recent",
    "recently", "since", "so", "far", "the", "this", "time", "to", "today", "until", "w", "week",
    "weekend", "weeks", "y", "year", "years", "yesterday",
];

/// Checked in order; the first that matches names the failure.
const RESULTS: &[(&str, &str)] = &[
    ("truncated", r"\bwas not run: the response hit the output token limit\b"),
    ("malformed_args", r"\bwas not run: its arguments are not a valid json object\b"),
    ("timeout", r"\b(time(?:d)? out|timeout|deadline|elapsed)\b|\bexceeded \d+ seconds?\b"),
    ("invalid_tool", r"\b(unknown tool|method not found)\b"),
    (
        "invalid_args",
        r"\b(invalid|malformed|bad request|schema|argument|arguments|args)\b|\b(missing field|invalid type|unknown variant)\b|\bfailed to deserialize parameters\b|\b(unrecognized timewindow|timewindow(?:\.[a-z]+| calendar year)? must be)\b",
    ),
    (
        "precondition",
        r"\brequires an active realtime vrchat session\b|\bcurrent user unknown\b|\bnot configured\b",
    ),
    ("not_found", r"\b(not found|no match|no matching|notfound)\b|\bno\b.{0,48}\bmatched\b"),
    ("db_error", r"\b(database|sqlite|sql|db|connection)\b"),
];

pub fn tool_error(backend: &Backend, source: &str, args: &str, summary: &str) {
    send(
        backend,
        json!({
            "type": "assistantToolError",
            "source": trimmed(source),
            "summary": tool_summary(args, summary),
        }),
    );
}

pub fn turn_error(backend: &Backend, code: &str, message: &str) {
    if code != "cancelled" {
        send(
            backend,
            json!({ "type": "assistantTurnError", "code": code, "summary": trimmed(message) }),
        );
    }
}

fn send(backend: &Backend, event: Value) {
    backend.send("app__telemetry_record_events", move |host| async move {
        let event = serde_json::from_value(event).map_err(|error| error.to_string())?;
        host.record_telemetry_events(vec![event]);
        Ok::<_, String>(())
    });
}

fn trimmed(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !text.is_empty())
}

pub(super) fn tool_summary(args: &str, summary: &str) -> Option<String> {
    let result = classify(summary).map(|result| format!("result={result}"));
    let parts: Vec<String> = [summarise_args(args), result].into_iter().flatten().collect();
    Some(parts.join("; ")).filter(|text| !text.is_empty())
}

fn classify(summary: &str) -> Option<&'static str> {
    let text = summary.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    let found = RESULTS
        .iter()
        .find(|(_, pattern)| Regex::new(pattern).is_ok_and(|regex| regex.is_match(&text)));
    Some(found.map_or("error", |(name, _)| name))
}

fn summarise_args(args: &str) -> Option<String> {
    if args.trim().is_empty() {
        return None;
    }
    let Ok(parsed) = serde_json::from_str::<Value>(args) else {
        return Some("args=<text>".to_owned());
    };
    let Value::Object(map) = parsed else { return Some("args=<value>".to_owned()) };
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_by_key(|(key, _)| key.as_str());
    let shapes: Vec<String> = entries
        .into_iter()
        .take(8)
        .map(|(key, value)| format!("{key}={}", shape(key, value)))
        .collect();
    Some(shapes.join(", ")).filter(|text| !text.is_empty())
}

fn shape(key: &str, value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::Array(_) => "<array>".to_owned(),
        Value::Object(_) => "<object>".to_owned(),
        Value::String(text) => {
            let text = text.trim();
            let token = |c: char| c.is_ascii_alphanumeric() || "_.:-".contains(c);
            if SAFE_KEYS.contains(&key) && (1..=32).contains(&text.len()) && text.chars().all(token)
            {
                return text.to_owned();
            }
            let phrase = TIME_KEYS.contains(&key).then(|| time_phrase(text)).flatten();
            phrase.unwrap_or_else(|| "<text>".to_owned())
        }
    }
}

/// A short phrase such as "last 3 weeks", with any unfamiliar word blanked.
fn time_phrase(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if !(2..=6).contains(&words.len()) {
        return None;
    }
    let numeric = |word: &str| {
        let digits = word.chars().take_while(char::is_ascii_digit).count();
        let rest = &word[digits..];
        (1..=4).contains(&digits) && rest.len() <= 2 && rest.chars().all(|c| c.is_ascii_lowercase())
    };
    let kept: Vec<&str> = words
        .into_iter()
        .map(|word| if numeric(word) || TIME_WORDS.contains(&word) { word } else { "<word>" })
        .collect();
    Some(kept.join(" "))
}
