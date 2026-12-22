//! What the event editor holds, what is wrong with it and what it sends.

use chrono::{DateTime, Duration, Local, NaiveDateTime, TimeZone, Timelike, Utc};
use rune::TextEdit;
use serde_json::{Value, json};

use super::model::{str_of, strings};

pub const CATEGORIES: [&str; 13] = [
    "arts", "avatars", "dance", "education", "exploration", "film_media", "gaming", "hangout",
    "music", "other", "performance", "roleplaying", "wellness",
];
pub const PLATFORMS: [&str; 3] = ["standalonewindows", "android", "ios"];
pub const WEEKDAYS: [(&str, &str); 7] = [
    ("MO", "monday"), ("TU", "tuesday"), ("WE", "wednesday"), ("TH", "thursday"),
    ("FR", "friday"), ("SA", "saturday"), ("SU", "sunday"),
];
pub const REPEATS: [&str; 4] = ["none", "weekly", "monthly", "yearly"];
pub const PATTERNS: [&str; 4] = ["every_week", "weekdays", "weekend", "custom"];
pub const ENDS: [&str; 3] = ["never", "afterOccurrences", "afterDate"];
pub const TITLE_MAX: usize = 64;
pub const DESCRIPTION_MAX: usize = 1024;
pub const TAG_LIMIT: usize = 5;
pub const LANGUAGE_LIMIT: usize = 3;
const MINUTES_MAX: u32 = 60;
/// How dates are typed: local time.
pub const INPUT: &str = "%Y-%m-%d %H:%M";

#[derive(Debug, Clone, Default)]
pub struct Form {
    /// Empty for a new event.
    pub event_id: String,
    pub series_occurrence: bool,
    pub had_recurrence: bool,
    pub title: TextEdit,
    pub description: TextEdit,
    pub starts: TextEdit,
    pub ends: TextEdit,
    pub public: bool,
    pub category: String,
    pub tags: TextEdit,
    pub languages: Vec<String>,
    pub platforms: Vec<String>,
    pub role_ids: Vec<String>,
    pub notify: bool,
    pub host_minutes: TextEdit,
    pub guest_minutes: TextEdit,
    pub close_minutes: TextEdit,
    pub repeat: String,
    pub interval: TextEdit,
    pub pattern: String,
    pub days: Vec<String>,
    pub repeat_end: String,
    pub count: TextEdit,
    pub end_date: TextEdit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Title,
    Description,
    Dates,
    DateRange,
    StartInPast,
    Minutes,
}

fn edit(text: impl Into<String>) -> TextEdit {
    TextEdit::new(text.into())
}

pub fn parse_local(text: &str) -> Option<DateTime<Utc>> {
    let naive = NaiveDateTime::parse_from_str(text.trim().replace('T', " ").as_str(), INPUT).ok()?;
    Local.from_local_datetime(&naive).earliest().map(|at| at.with_timezone(&Utc))
}

fn shown(text: &str) -> String {
    DateTime::parse_from_rfc3339(text)
        .map(|at| at.with_timezone(&Local).format(INPUT).to_string())
        .unwrap_or_default()
}

fn pattern_of(days: &[String]) -> &'static str {
    let mut sorted: Vec<&str> = days.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    match sorted.as_slice() {
        [] => "every_week",
        ["FR", "MO", "TH", "TU", "WE"] => "weekdays",
        ["SA", "SU"] => "weekend",
        _ => "custom",
    }
}

impl Form {
    /// A two hour event from the next full hour.
    pub fn create(now: DateTime<Local>) -> Self {
        let hour = now.with_minute(0).and_then(|at| at.with_second(0)).unwrap_or(now);
        let start = hour + Duration::hours(1);
        Self {
            starts: edit(start.format(INPUT).to_string()),
            ends: edit((start + Duration::hours(2)).format(INPUT).to_string()),
            category: "other".to_owned(),
            host_minutes: edit("60"),
            guest_minutes: edit("5"),
            close_minutes: edit("5"),
            repeat: "none".to_owned(),
            interval: edit("1"),
            pattern: "every_week".to_owned(),
            days: vec!["SA".to_owned()],
            repeat_end: "never".to_owned(),
            count: edit("1"),
            ..Self::default()
        }
    }

    pub fn of(event: &Value, now: DateTime<Local>) -> Self {
        let base = Self::create(now);
        let recurrence = &event["recurrence"];
        let frequency = str_of(recurrence, "frequency");
        let repeating = REPEATS.contains(&frequency) && frequency != "none";
        let days = strings(&recurrence["daysOfWeek"]);
        let end = &recurrence["end"];
        let minutes = |key: &str, fallback: &TextEdit| {
            event[key].as_u64().map_or_else(|| fallback.clone(), |value| edit(value.to_string()))
        };
        let end_type = str_of(end, "type");
        Self {
            event_id: super::events_model::id(event).to_owned(),
            series_occurrence: !str_of(event, "seriesId").is_empty(),
            had_recurrence: repeating,
            title: edit(str_of(event, "title")),
            description: edit(str_of(event, "description")),
            starts: edit(shown(str_of(event, "startsAt"))),
            ends: edit(shown(str_of(event, "endsAt"))),
            public: str_of(event, "accessType") == "public",
            category: match str_of(event, "category") {
                "" => "other".to_owned(),
                category => category.to_owned(),
            },
            tags: edit(strings(&event["tags"]).join(", ")),
            languages: strings(&event["languages"]),
            platforms: strings(&event["platforms"]),
            role_ids: strings(&event["roleIds"]),
            notify: false,
            host_minutes: minutes("hostEarlyJoinMinutes", &base.host_minutes),
            guest_minutes: minutes("guestEarlyJoinMinutes", &base.guest_minutes),
            close_minutes: minutes("closeInstanceAfterEndMinutes", &base.close_minutes),
            repeat: if repeating { frequency.to_owned() } else { "none".to_owned() },
            interval: edit(recurrence["interval"].as_u64().unwrap_or(1).max(1).to_string()),
            pattern: pattern_of(&days).to_owned(),
            days: if days.is_empty() { base.days.clone() } else { days },
            repeat_end: if ENDS.contains(&end_type) { end_type.to_owned() } else { "never".to_owned() },
            count: edit(end["count"].as_u64().unwrap_or(1).max(1).to_string()),
            end_date: edit(shown(str_of(end, "date"))),
        }
    }

    fn minutes(&self) -> Option<[u32; 3]> {
        let read = |edit: &TextEdit| edit.text.trim().parse::<u32>().ok().filter(|value| *value <= MINUTES_MAX);
        Some([read(&self.host_minutes)?, read(&self.guest_minutes)?, read(&self.close_minutes)?])
    }

    pub fn faults(&self, now: DateTime<Utc>) -> Vec<Fault> {
        let mut faults = Vec::new();
        if self.title.text.trim().is_empty() || self.title.text.chars().count() > TITLE_MAX {
            faults.push(Fault::Title);
        }
        let description = self.description.text.trim();
        if description.is_empty() || description.chars().count() > DESCRIPTION_MAX {
            faults.push(Fault::Description);
        }
        match (parse_local(&self.starts.text), parse_local(&self.ends.text)) {
            (Some(start), Some(end)) => {
                if end <= start {
                    faults.push(Fault::DateRange);
                }
                if self.event_id.is_empty() && start <= now {
                    faults.push(Fault::StartInPast);
                }
            }
            _ => faults.push(Fault::Dates),
        }
        if self.minutes().is_none() {
            faults.push(Fault::Minutes);
        }
        faults
    }

    pub fn tag_list(&self) -> Vec<String> {
        self.tags.text.split(',').map(str::trim).filter(|tag| !tag.is_empty()).take(TAG_LIMIT).map(str::to_owned).collect()
    }

    fn recurrence(&self, timezone: &str) -> Value {
        if self.series_occurrence || self.repeat == "none" {
            return Value::Null;
        }
        let number = |edit: &TextEdit| edit.text.trim().parse::<u32>().unwrap_or(1).max(1);
        let days: Vec<&str> = match (self.repeat.as_str(), self.pattern.as_str()) {
            ("weekly", "weekdays") => vec!["MO", "TU", "WE", "TH", "FR"],
            ("weekly", "weekend") => vec!["SA", "SU"],
            ("weekly", "custom") => self.days.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        };
        let end = match self.repeat_end.as_str() {
            "afterOccurrences" => json!({ "type": "afterOccurrences", "count": number(&self.count) }),
            "afterDate" => parse_local(&self.end_date.text).map_or(Value::Null, |at| {
                json!({ "type": "afterDate", "date": at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true) })
            }),
            _ => Value::Null,
        };
        let mut rule = json!({
            "frequency": self.repeat,
            "interval": number(&self.interval),
            "timezone": timezone,
            "daysOfWeek": days,
        });
        if !end.is_null() {
            rule["end"] = end;
        }
        rule
    }

    /// The body the server takes, or `None` while the form has a fault.
    pub fn mutation(&self, image_id: &str, timezone: &str) -> Option<Value> {
        let iso = |text: &str| parse_local(text).map(|at| at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
        let [host, guest, close] = self.minutes()?;
        let mut languages = self.languages.clone();
        languages.truncate(LANGUAGE_LIMIT);
        let recurrence = self.recurrence(timezone);
        let mut body = json!({
            "title": self.title.text.trim(),
            "description": self.description.text.trim(),
            "startsAt": iso(&self.starts.text)?,
            "endsAt": iso(&self.ends.text)?,
            "category": self.category,
            "accessType": if self.public { "public" } else { "group" },
            "tags": self.tag_list(),
            "languages": languages,
            "platforms": self.platforms,
            "roleIds": self.role_ids,
            "imageId": (!image_id.is_empty()).then_some(image_id),
            "sendCreationNotification": self.event_id.is_empty() && self.notify,
            "hostEarlyJoinMinutes": host,
            "guestEarlyJoinMinutes": guest,
            "closeInstanceAfterEndMinutes": close,
        });
        if !recurrence.is_null() {
            body["recurrence"] = recurrence;
        }
        Some(body)
    }
}

/// The IANA name of this machine's time zone.
pub fn timezone() -> String {
    std::env::var("TZ")
        .ok()
        .map(|zone| zone.trim_start_matches(':').to_owned())
        .filter(|zone| zone.contains('/'))
        .or_else(|| {
            let link = std::fs::read_link("/etc/localtime").ok()?;
            link.to_str()?.split_once("zoneinfo/").map(|(_, zone)| zone.to_owned())
        })
        .unwrap_or_else(|| "UTC".to_owned())
}
