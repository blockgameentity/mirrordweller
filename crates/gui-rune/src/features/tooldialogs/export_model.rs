//! The text each list export produces.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

/// `formatCsvField`: quoted when it holds a comma, a quote or a control char.
pub(super) fn csv(text: &str) -> String {
    if text.contains(',') || text.contains('"') || text.chars().any(|c| u32::from(c) <= 31) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// `replaceBioSymbols` undone: VRChat stores look-alikes of these in a bio.
pub(super) fn plain_bio(bio: &str) -> String {
    const PAIRS: [(char, char); 26] = [
        ('＠', '@'), ('＃', '#'), ('＄', '$'), ('％', '%'), ('＆', '&'), ('＝', '='),
        ('＋', '+'), ('⁄', '/'), ('＼', '\\'), (';', ';'), ('˸', ':'), ('‚', ','),
        ('？', '?'), ('ǃ', '!'), ('＂', '"'), ('≺', '<'), ('≻', '>'), ('․', '.'),
        ('＾', '^'), ('｛', '{'), ('｝', '}'), ('［', '['), ('］', ']'), ('（', '('),
        ('）', ')'), ('｜', '|'),
    ];
    bio.chars()
        .map(|c| PAIRS.iter().find(|(like, _)| *like == c).map_or(c, |(_, real)| *real))
        .collect()
}

/// The Discord name someone wrote in their status or bio.
pub(super) fn discord_name(status: &str, bio: &str) -> Option<String> {
    static PATTERN: OnceLock<Option<Regex>> = OnceLock::new();
    let pattern = PATTERN
        .get_or_init(|| Regex::new("(?i)(?:discord|dc|dis)(?: |=|:|\u{02f8}|;)(.*)").ok())
        .as_ref()?;
    [status, plain_bio(bio).as_str()].iter().find_map(|text| {
        let found = pattern.captures(text)?.get(1)?.as_str().trim().to_owned();
        (!found.is_empty()).then_some(found)
    })
}

/// A friend as the exports need them.
#[derive(Debug, Clone, Default)]
pub(super) struct Person {
    pub id: String,
    pub name: String,
    pub status: String,
}

pub(super) fn discord_csv(people: &[Person], bios: &HashMap<String, String>) -> String {
    let mut lines = vec!["DisplayName,DiscordName".to_owned()];
    for person in people {
        let bio = bios.get(&person.id).map_or("", String::as_str);
        if let Some(found) = discord_name(&person.status, bio) {
            let name = if person.name.is_empty() { &person.id } else { &person.name };
            lines.push(format!("{},{}", csv(name), csv(&found)));
        }
    }
    lines.join("\n")
}

pub(super) fn friends_csv(people: &[Person], memos: &HashMap<String, String>) -> String {
    let mut lines = vec!["UserID,DisplayName,LocalNote".to_owned()];
    for person in people {
        let memo = memos.get(&person.id).map_or(String::new(), |memo| memo.replace('\n', " "));
        lines.push(format!("{},{},{}", csv(&person.id), csv(&person.name), csv(&memo)));
    }
    lines.join("\n")
}

/// `{"friends": [ids]}`, indented by four as the importer expects to show it.
pub(super) fn friends_json(people: &[Person]) -> String {
    if people.is_empty() {
        return "{\n    \"friends\": []\n}".to_owned();
    }
    let ids: Vec<String> = people
        .iter()
        .map(|person| format!("        {}", serde_json::Value::from(person.id.as_str())))
        .collect();
    format!("{{\n    \"friends\": [\n{}\n    ]\n}}", ids.join(",\n"))
}

pub(super) fn avatars_csv(avatars: &[serde_json::Value]) -> String {
    let mut lines = vec!["AvatarID,AvatarName".to_owned()];
    for avatar in avatars.iter().filter(|avatar| avatar.is_object()) {
        lines.push(format!(
            "{},{}",
            csv(avatar["id"].as_str().unwrap_or_default()),
            csv(avatar["name"].as_str().unwrap_or_default())
        ));
    }
    lines.join("\n")
}
