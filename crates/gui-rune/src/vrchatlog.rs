//! VRChat log-file viewer helpers, ported 1:1 from
//! `src/features/tools/vrchat-log/vrchatLogHelpers.ts`.

use serde_json::{Value, json};

/// `LOG_LEVELS`.
pub static LEVELS: &[&str] = &["Debug", "Warning", "Error"];
/// `ALL_CATEGORY_VALUE`.
pub const ALL_CATEGORY: &str = "__all__";
/// `PAGE_LIMIT`.
pub const PAGE_LIMIT: usize = 350;
/// `TAIL_LIMIT`.
pub const TAIL_LIMIT: usize = 300;
/// `MAX_CLIENT_ENTRIES`.
pub const MAX_CLIENT_ENTRIES: usize = 2500;
/// `FOLLOW_INTERVAL_MS`.
pub const FOLLOW_INTERVAL_MS: u64 = 2000;
/// `LOG_ROW_HEIGHT`.
pub const ROW_HEIGHT: f32 = 30.0;
/// `LOG_HEADER_HEIGHT`.
pub const HEADER_HEIGHT: f32 = 30.0;
/// `LOG_ROW_OVERSCAN`.
pub const ROW_OVERSCAN: usize = 18;
/// `LOG_LOAD_OLDER_HEIGHT`.
pub const LOAD_OLDER_HEIGHT: f32 = 40.0;
/// `LOG_TABLE_GRID_CLASS`.
pub const TABLE_GRID_CLASS: &str =
    "grid-cols-[64px_172px_78px_minmax(136px,190px)_minmax(420px,1fr)]";

/// `isVrchatLogLevel`.
#[must_use]
pub fn is_level(value: &str) -> bool {
    LEVELS.contains(&value)
}

/// `normalizePrefs` result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefs {
    pub levels: Vec<String>,
    pub categories: Vec<String>,
    pub search_query: String,
    pub search_case_sensitive: bool,
    pub search_regex: bool,
    pub follow_latest: bool,
    pub recent_file_name: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self::normalize(None)
    }
}

impl Prefs {
    /// `normalizePrefs`.
    #[must_use]
    pub fn normalize(stored: Option<&Value>) -> Self {
        let object = stored.filter(|value| value.is_object());
        let get = |key: &str| object.and_then(|value| value.get(key));

        let levels: Vec<String> = match get("levels").and_then(Value::as_array) {
            Some(values) => values
                .iter()
                .filter_map(Value::as_str)
                .filter(|value| is_level(value))
                .map(str::to_owned)
                .collect(),
            None => LEVELS.iter().map(|level| (*level).to_owned()).collect(),
        };
        let levels = if levels.is_empty() {
            LEVELS.iter().map(|level| (*level).to_owned()).collect()
        } else {
            levels
        };

        let categories = match get("categories").and_then(Value::as_array) {
            Some(values) => values
                .iter()
                .filter_map(Value::as_str)
                // `filter(Boolean)` drops empty strings.
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect(),
            None => match get("category").and_then(Value::as_str) {
                Some(category) if !category.is_empty() && category != ALL_CATEGORY => {
                    vec![category.to_owned()]
                }
                _ => Vec::new(),
            },
        };

        let flag = |key: &str, fallback: bool| -> bool {
            get(key).and_then(Value::as_bool).unwrap_or(fallback)
        };
        let text = |key: &str| -> String {
            get(key)
                .and_then(Value::as_str)
                // `value?.x || ''`: an empty string is not a value.
                .filter(|value| !value.is_empty())
                .unwrap_or("")
                .to_owned()
        };

        Self {
            levels,
            categories,
            search_query: text("searchQuery"),
            search_case_sensitive: flag("searchCaseSensitive", false),
            search_regex: flag("searchRegex", false),
            follow_latest: flag("followLatest", true),
            recent_file_name: text("recentFileName"),
        }
    }

    /// `writeVrchatLogViewerPrefs`: the JSON shape it stores.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "levels": self.levels,
            "categories": self.categories,
            "searchQuery": self.search_query,
            "searchCaseSensitive": self.search_case_sensitive,
            "searchRegex": self.search_regex,
            "followLatest": self.follow_latest,
            "recentFileName": self.recent_file_name,
        })
    }
}

/// `fileLabel`.
#[must_use]
pub fn file_label(file_name: &str, size: f64, latest: bool, latest_label: &str) -> String {
    let size = crate::bytes::format_bytes(size);
    if latest {
        format!("{file_name} ({size}, {latest_label})")
    } else {
        format!("{file_name} ({size})")
    }
}

const ERROR_CLASS: &str = "bg-red-50 text-red-700 dark:bg-red-950 dark:text-red-300";
const WARNING_CLASS: &str = "bg-amber-50 text-amber-700 dark:bg-amber-950 dark:text-amber-300";
const DEBUG_CLASS: &str = "bg-sky-50 text-sky-700 dark:bg-sky-950 dark:text-sky-300";

/// `levelClassName`.
#[must_use]
pub fn level_class(level: &str) -> &'static str {
    match level {
        "Error" => ERROR_CLASS,
        "Warning" => WARNING_CLASS,
        _ => DEBUG_CLASS,
    }
}

/// `levelChipClassName`: muted when the level is not active.
#[must_use]
pub fn level_chip_class(level: &str, active: bool) -> &'static str {
    if !active {
        return "text-muted-foreground";
    }
    level_class(level)
}

/// A highlight matcher: the query, its flags and the compiled pattern.
#[derive(Debug, Clone)]
pub struct Matcher {
    /// `None` for a literal search, which is a case-insensitive substring test.
    regex: Option<regex::Regex>,
    literal: String,
    case_sensitive: bool,
}

impl Matcher {
    /// `buildLogHighlightMatcher`: `None` when the query is empty or the regex
    /// does not compile.
    #[must_use]
    pub fn build(query: &str, case_sensitive: bool, use_regex: bool) -> Option<Self> {
        let pattern = query.trim();
        if pattern.is_empty() {
            return None;
        }
        if !use_regex {
            return Some(Self {
                regex: None,
                literal: if case_sensitive {
                    pattern.to_owned()
                } else {
                    pattern.to_lowercase()
                },
                case_sensitive,
            });
        }
        let compiled = if case_sensitive {
            regex::Regex::new(pattern)
        } else {
            regex::RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
        };
        compiled.ok().map(|regex| Self {
            regex: Some(regex),
            literal: String::new(),
            case_sensitive,
        })
    }

    /// `splitLogHighlight`: the text chopped into matched and unmatched runs.
    #[must_use]
    pub fn split(&self, text: &str) -> Vec<Segment> {
        if text.is_empty() {
            return vec![Segment {
                text: text.to_owned(),
                matched: false,
            }];
        }
        let mut segments: Vec<Segment> = Vec::new();
        match &self.regex {
            Some(regex) => {
                let mut cursor = 0usize;
                // Byte offsets, so multi-byte text is never split.
                for found in regex.find_iter(text) {
                    if found.start() > cursor {
                        segments.push(Segment {
                            text: text[cursor..found.start()].to_owned(),
                            matched: false,
                        });
                    }
                    if !found.is_empty() {
                        segments.push(Segment {
                            text: found.as_str().to_owned(),
                            matched: true,
                        });
                        cursor = found.end();
                    }
                }
                if cursor < text.len() {
                    segments.push(Segment {
                        text: text[cursor..].to_owned(),
                        matched: false,
                    });
                }
            }
            None => {
                let haystack = if self.case_sensitive {
                    text.to_owned()
                } else {
                    text.to_lowercase()
                };
                let mut cursor = 0usize;
                while let Some(index) = haystack[cursor..].find(&self.literal) {
                    let start = cursor + index;
                    let end = start + self.literal.len();
                    if start > cursor {
                        segments.push(Segment {
                            text: text[cursor..start].to_owned(),
                            matched: false,
                        });
                    }
                    segments.push(Segment {
                        text: text[start..end].to_owned(),
                        matched: true,
                    });
                    cursor = end;
                }
                if cursor < text.len() {
                    segments.push(Segment {
                        text: text[cursor..].to_owned(),
                        matched: false,
                    });
                }
            }
        }
        if segments.is_empty() {
            return vec![Segment {
                text: text.to_owned(),
                matched: false,
            }];
        }
        segments
    }
}

/// One run of highlightable text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub matched: bool,
}

/// A log entry, as `VrchatLogEntryOutput`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    pub file_name: String,
    pub line_number: i64,
    pub timestamp: String,
    pub level: String,
    pub category: Option<String>,
    pub message: String,
    pub raw: Option<String>,
    pub continuation_lines: Vec<String>,
}

/// `entryKey`.
#[must_use]
pub fn entry_key(entry: &Entry) -> String {
    format!("{}:{}", entry.file_name, entry.line_number)
}

/// `mergeEntries`: last write wins per key, sorted by line number, optionally
/// trimmed to the newest entries.
#[must_use]
pub fn merge_entries(current: &[Entry], incoming: &[Entry], trim_to_newest: bool) -> Vec<Entry> {
    let mut merged: Vec<Entry> = Vec::new();
    let mut index_of: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for entry in current.iter().chain(incoming.iter()) {
        let key = entry_key(entry);
        match index_of.get(&key) {
            Some(index) => merged[*index] = entry.clone(),
            None => {
                index_of.insert(key, merged.len());
                merged.push(entry.clone());
            }
        }
    }
    // A stable sort on line number, as the JS `.sort` is stable.
    merged.sort_by_key(|entry| entry.line_number);
    if trim_to_newest && merged.len() > MAX_CLIENT_ENTRIES {
        return merged[merged.len() - MAX_CLIENT_ENTRIES..].to_vec();
    }
    merged
}

/// `mergeLogCategories`: the union, sorted.
#[must_use]
pub fn merge_categories(current: &[String], incoming: &[Entry]) -> Vec<String> {
    let mut set: std::collections::BTreeSet<String> = current.iter().cloned().collect();
    for entry in incoming {
        if let Some(category) = entry.category.as_deref().filter(|value| !value.is_empty()) {
            set.insert(category.to_owned());
        }
    }
    set.into_iter().collect()
}

/// `entryToText`: the raw (or synthesised) first line plus the continuations.
#[must_use]
pub fn entry_text(entry: &Entry) -> String {
    let first = match entry.raw.as_deref().filter(|raw| !raw.is_empty()) {
        Some(raw) => raw.to_owned(),
        None => format!("{} {} - {}", entry.timestamp, entry.level, entry.message),
    };
    std::iter::once(first)
        .chain(entry.continuation_lines.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `entryMessageText`: the message plus the continuations.
#[must_use]
pub fn entry_message_text(entry: &Entry) -> String {
    std::iter::once(entry.message.clone())
        .chain(entry.continuation_lines.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
#[path = "vrchatlog_tests.rs"]
mod tests;
