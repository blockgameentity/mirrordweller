//! The entries and the two files made from them.

use std::collections::BTreeMap;

use serde_json::{json, Value};

const MISSING_TEXT: &str = "No local license text was generated for this entry.";
const IJG_CREDIT: &str =
    "This software is based in part on the work of the Independent JPEG Group.";
const RULE: &str = "========================================";

#[derive(Clone, Default)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub source_type: &'static str,
    pub source_label: &'static str,
    pub project_url: String,
    pub notice_texts: Vec<String>,
}

impl Entry {
    pub fn needs_review(&self) -> bool {
        self.license.is_empty() && self.notice_texts.is_empty()
    }

    fn label(&self) -> String {
        let mut label = self.name.clone();
        if !self.version.is_empty() {
            label.push_str(&format!(" {}", self.version));
        }
        if !self.license.is_empty() {
            label.push_str(&format!(" ({})", self.license));
        }
        label
    }
}

pub fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").trim().to_owned()
}

pub fn sanitize_id(value: &str) -> String {
    value
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The position of `value`, added at the end when it is new.
fn position<T: PartialEq>(list: &mut Vec<T>, value: T) -> usize {
    list.iter()
        .position(|known| *known == value)
        .unwrap_or_else(|| {
            list.push(value);
            list.len() - 1
        })
}

/// Every license text once, with the packages that use it.
pub fn text(entries: &[Entry], generated: &str) -> String {
    let mut out = format!("Mirrordweller Third-Party Notices\n\nGenerated: {generated}\n\n");
    let is_ijg = |entry: &Entry| {
        entry
            .license
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word == "IJG")
    };
    if entries.iter().any(is_ijg) {
        out.push_str(&format!("{IJG_CREDIT}\n\n"));
    }

    let mut groups: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        groups.entry(entry.source_label).or_default().push(entry);
    }
    for (label, group) in groups {
        out.push_str(&format!("{RULE}\n{label}\n{RULE}\n\n"));
        let mut texts: Vec<&str> = Vec::new();
        let mut users: Vec<Vec<String>> = Vec::new();
        for entry in &group {
            for text in &entry.notice_texts {
                let index = position(&mut texts, text);
                users.resize(texts.len(), Vec::new());
                users[index].push(entry.label());
            }
        }
        for (text, users) in texts.iter().zip(users) {
            out.push_str("## Used by\n");
            for user in users {
                out.push_str(&format!("- {user}\n"));
            }
            out.push_str(&format!("\n{text}\n\n"));
        }
        for entry in group.iter().filter(|entry| entry.notice_texts.is_empty()) {
            out.push_str(&format!("## {}\n\n{MISSING_TEXT}\n\n", entry.label()));
        }
    }
    format!("{}\n", out.trim_end())
}

/// What the About page reads: entries point into one list of texts.
pub fn manifest(entries: &[Entry], generated: &str) -> Value {
    let mut texts: Vec<&str> = Vec::new();
    let entries: Vec<Value> = entries
        .iter()
        .map(|entry| {
            let indexes: Vec<usize> = entry
                .notice_texts
                .iter()
                .map(|text| position(&mut texts, text))
                .collect();
            json!({
                "id": entry.id,
                "name": entry.name,
                "version": entry.version,
                "license": entry.license,
                "sourceType": entry.source_type,
                "sourceLabel": entry.source_label,
                "projectUrl": entry.project_url,
                "needsReview": entry.needs_review(),
                "noticeTextIndexes": indexes,
            })
        })
        .collect();
    json!({
        "generatedAt": generated,
        "noticePath": "licenses/THIRD_PARTY_NOTICES.txt",
        "noticeTexts": texts,
        "entries": entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, license: &str, text: &str) -> Entry {
        Entry {
            name: name.into(),
            license: license.into(),
            source_label: "Rust dependency",
            notice_texts: Some(text)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .into_iter()
                .collect(),
            ..Entry::default()
        }
    }

    #[test]
    fn ids_come_from_package_names() {
        assert_eq!(sanitize_id(" @Scope/Package 1.0 "), "scope-package-1-0");
    }

    #[test]
    fn a_shared_text_is_written_once_and_lists_every_package_that_uses_it() {
        let notice = text(
            &[
                entry("Alpha", "", ""),
                entry("Beta", "MIT", "Shared notice"),
                entry("Gamma", "MIT", "Shared notice"),
            ],
            "now",
        );
        assert!(notice.contains("Rust dependency"));
        assert!(notice.contains("## Used by\n- Beta (MIT)\n- Gamma (MIT)\n\nShared notice"));
        assert_eq!(notice.matches("Shared notice").count(), 1);
        assert!(notice.contains(&format!("## Alpha\n\n{MISSING_TEXT}")));
        assert!(notice.ends_with('\n'));
    }

    #[test]
    fn the_jpeg_group_is_credited_only_when_its_code_is_bundled() {
        let mit = entry("Beta", "MIT", "");
        let ijg = entry("jpeg-encoder", "(MIT OR Apache-2.0) AND IJG", "");
        assert!(!text(std::slice::from_ref(&mit), "now").contains(IJG_CREDIT));
        assert_eq!(text(&[mit, ijg], "now").matches(IJG_CREDIT).count(), 1);
    }

    #[test]
    fn the_manifest_stores_each_text_once() {
        let manifest = manifest(
            &[
                entry("Beta", "", "Shared notice"),
                entry("Gamma", "", "Shared notice"),
                entry("Alpha", "", ""),
            ],
            "now",
        );
        assert_eq!(manifest["noticeTexts"], json!(["Shared notice"]));
        let indexes: Vec<_> = (0..3)
            .map(|i| &manifest["entries"][i]["noticeTextIndexes"])
            .collect();
        assert_eq!(indexes, [&json!([0]), &json!([0]), &json!([])]);
        assert_eq!(manifest["entries"][2]["needsReview"], true);
    }
}
