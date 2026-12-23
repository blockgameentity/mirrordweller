//! Release versions and the localized notes inside a release's body.

use std::cmp::Ordering;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Version {
    pub core: (u32, u32, u32),
    pub beta: Option<u32>,
}

impl Version {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let (core, beta) = match text.split_once("-beta.") {
            Some((core, beta)) => (core, Some(number(beta).filter(|n| (1..=999_999).contains(n))?)),
            None => (text, None),
        };
        let mut parts = core.split('.');
        let major = number(parts.next()?).filter(|n| (1..=99).contains(n))?;
        let minor = number(parts.next()?).filter(|n| *n <= 999)?;
        let patch = number(parts.next()?).filter(|n| *n <= 999)?;
        parts.next().is_none().then_some(Self { core: (major, minor, patch), beta })
    }

    pub(super) fn channel(&self) -> &'static str {
        if self.beta.is_some() { "beta" } else { "stable" }
    }

    pub(super) fn canonical(&self) -> String {
        let (major, minor, patch) = self.core;
        match self.beta {
            Some(beta) => format!("{major}.{minor}.{patch}-beta.{beta}"),
            None => format!("{major}.{minor}.{patch}"),
        }
    }

    /// A release is newer than its own betas.
    pub(super) fn order(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| match (self.beta, other.beta) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => a.cmp(&b),
        })
    }
}

/// A number without a leading zero.
fn number(text: &str) -> Option<u32> {
    let plain = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (plain && (text.len() == 1 || !text.starts_with('0'))).then(|| text.parse().ok()).flatten()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Release {
    pub version: Version,
    pub published_at: String,
    pub body: String,
}

/// The releases of `channel` in a GitHub answer, newest first.
pub(super) fn releases(data: &Value, channel: &str) -> Vec<Release> {
    let mut out: Vec<Release> = data
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|release| {
            let version = Version::parse(release["tag_name"].as_str()?)?;
            let beta = release["prerelease"] == true;
            (beta == version.beta.is_some() && version.channel() == channel).then(|| Release {
                version,
                published_at: release["published_at"].as_str().unwrap_or_default().to_owned(),
                body: release["body"].as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.version.order(&a.version));
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub lang: String,
    pub markdown: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Notes {
    /// Shown above the notes in every language.
    pub note: String,
    pub entries: Vec<Entry>,
}

struct Patterns {
    block: Regex,
    note: Regex,
    anchor: Regex,
}

fn patterns() -> Option<&'static Patterns> {
    static PATTERNS: OnceLock<Option<Patterns>> = OnceLock::new();
    PATTERNS
        .get_or_init(|| {
            Some(Patterns {
                block: Regex::new(
                    r"(?is)<!--\s*vrcx-0-changelog:start\s+tag\s*=\s*vrcx-0-v\d+-([a-z]{2}(?:-[a-z]{2})?)\s*-->(.*?)<!--\s*vrcx-0-changelog:end\s*-->",
                )
                .ok()?,
                note: Regex::new(r"(?is)<!--\s*vrcx-0-changelog:note\s*(.*?)-->").ok()?,
                anchor: Regex::new(r#"(?im)^\s*<a\s+(?:name|id)=["'][^"']+["']\s*></a>\s*(?:\r?\n)?"#)
                    .ok()?,
            })
        })
        .as_ref()
}

/// `zh_tw` and `ZH-tw` both mean `zh-TW`.
pub(super) fn language_tag(code: &str) -> String {
    let code = code.replace('_', "-");
    match code.split_once('-') {
        Some((base, region)) => format!("{}-{}", base.to_lowercase(), region.to_uppercase()),
        None => code.to_lowercase(),
    }
}

fn clean(patterns: &Patterns, markdown: &str) -> String {
    patterns.anchor.replace_all(markdown, "").trim().to_owned()
}

/// Splits a release body by language. A beta's body is one English text.
pub(super) fn notes(release: &Release) -> Notes {
    let Some(patterns) = patterns() else {
        let entry = Entry { lang: "en".into(), markdown: release.body.trim().to_owned() };
        return Notes { note: String::new(), entries: vec![entry] };
    };
    let whole = || Entry { lang: "en".into(), markdown: clean(patterns, &release.body) };
    let mut out = if release.version.beta.is_some() {
        Notes { note: String::new(), entries: vec![whole()] }
    } else {
        let note = patterns
            .note
            .captures(&release.body)
            .map_or_else(String::new, |found| clean(patterns, &found[1]));
        let mut entries: Vec<Entry> = Vec::new();
        for found in patterns.block.captures_iter(&release.body) {
            let markdown = clean(patterns, &found[2]);
            if markdown.is_empty() {
                continue;
            }
            let lang = language_tag(&found[1]);
            match entries.iter_mut().find(|entry| entry.lang == lang) {
                Some(entry) => entry.markdown = format!("{}\n\n{markdown}", entry.markdown),
                None => entries.push(Entry { lang, markdown }),
            }
        }
        if entries.is_empty() {
            entries.push(whole());
        }
        Notes { note, entries }
    };
    // The version already heads the section.
    let version = release.version.canonical();
    for entry in &mut out.entries {
        if let Some((first, rest)) = entry.markdown.split_once('\n') {
            if first.trim().trim_start_matches('v') == version {
                entry.markdown = rest.trim().to_owned();
            }
        }
    }
    out
}

/// The requested language, its base, English, or whatever there is.
pub(super) fn preferred<'a>(available: &[&'a str], wanted: &str) -> &'a str {
    let wanted = language_tag(wanted.trim());
    let base = wanted.split('-').next().unwrap_or_default().to_owned();
    [wanted.as_str(), base.as_str(), "en"]
        .iter()
        .find_map(|code| available.iter().find(|have| *have == code))
        .or_else(|| available.first())
        .copied()
        .unwrap_or("en")
}

pub(super) fn language_name(code: &str) -> &str {
    match code {
        "en" => "English",
        "ja" => "日本語",
        "ko" => "한국어",
        "zh-CN" => "简体中文",
        "zh-TW" => "繁體中文",
        other => other,
    }
}

/// Whether to announce this version: it differs from the last one started and
/// was not dismissed.
pub(super) fn announces(current: &str, last_started: &str, seen: &str) -> bool {
    let (current, last, seen) = (current.trim(), last_started.trim(), seen.trim());
    !current.is_empty() && !last.is_empty() && last != current && seen != current
}
